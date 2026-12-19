/* Shared search ranking and the optional Files side panel. */
const KladjeNavigation = (() => {
  "use strict";

  const fold = value => value.normalize("NFD").toLowerCase().replace(/\p{M}/gu, "");
  function score(text, word, scattered = true) {
    if (text === word) return 1000;
    const start = text.indexOf(word);
    if (start >= 0) return (start === 0 ? 900 : 800) - Math.min(start, 80);
    if (!scattered) return 0;
    // Favour initials and neighbouring letters over scattered matches.
    let at = 0, points = 0;
    for (const letter of word) {
      const match = text.indexOf(letter, at);
      if (match < 0) return 0;
      if (!match || /[\s_./\\-]/u.test(text[match - 1])) points += 10;
      if (match === at) points += 6;
      points -= Math.min(match - at, 5);
      at = match + letter.length;
    }
    return 400 + Math.min(150, Math.max(-150, points));
  }

  function rank(entries, query, title, context) {
    const words = fold(query).trim().split(/\s+/u).filter(Boolean);
    if (!words.length) return entries;
    const ranked = [];
    for (const entry of entries) {
      const name = fold(title(entry));
      const extra = fold(context(entry));
      let total = 0;
      for (const word of words) {
        // Skipped letters only count in the title. A long folder or menu path
        // contains almost any short word as scattered letters.
        const points = Math.max(score(name, word), score(extra, word, false) * 0.65);
        if (!points) { total = 0; break; }
        total += points;
      }
      if (total) ranked.push({entry, total});
    }
    return ranked.sort((a, b) => b.total - a.total).map(item => item.entry);
  }

  function createFiles({$, invoke, svgIcon, currentPath, open, onError}) {
    const input = $("folder-query"), list = $("folder-entries"), status = $("folder-status");
    const title = $("folder-title"), up = $("folder-up"), reset = $("folder-reset");
    const choose = $("folder-choose"), refresh = $("folder-refresh");
    let visible = false, chosen = false, children = [], generation = 0;
    let timer, pending, selected = 0, rows = [], documentPath;

    function cancel() {
      clearTimeout(timer);
      if (pending) invoke("cancel_folder_search", {request:pending}).catch(onError);
      pending = null;
      ++generation;
    }

    function focusRow(index) {
      if (!rows.length) return;
      rows[selected].tabIndex = -1;
      selected = Math.min(rows.length - 1, Math.max(0, index));
      rows[selected].tabIndex = 0;
      rows[selected].focus();
    }

    function visit(entry) {
      if (entry.directory) {
        children.push(entry.name);
        input.value = "";
        input.focus();
        return load();
      }
      return open(entry).catch(onError);
    }

    function showExcerpt(snippet, text, query) {
      // Render literal text, including Markdown or HTML from untrusted files.
      const offset = text.toLowerCase().indexOf(query.toLowerCase());
      if (offset < 0) { snippet.textContent = text; return; }
      const mark = document.createElement("mark");
      mark.textContent = text.slice(offset, offset + query.length);
      snippet.append(text.slice(0, offset), mark, text.slice(offset + query.length));
    }

    function row(entry, index) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "folder-entry";
      button.tabIndex = index ? -1 : 0;
      button.dataset.kind = entry.directory ? "folder" : entry.line ? "match" : "file";
      if (entry.path === currentPath()) button.setAttribute("aria-current", "true");
      const label = document.createElement("span");
      label.className = "folder-label";
      if (entry.line) {
        const parts = entry.name.split(/[\\/]/);
        label.textContent = [parts.pop(), parts.join("/")].filter(Boolean).join(" · ");
      } else {
        label.textContent = entry.name;
        button.append(svgIcon(entry.directory
          ? '<path d="M1.5 4a1 1 0 0 1 1-1H6l1.5 2h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1zM2 7h12"/>'
          : '<path d="M3.5 1.5h5.8l3.2 3.2v9.8h-9zM9 2v3h3M6 8h4M6 11h3"/>'));
      }
      button.append(label);
      if (entry.line) {
        const number = document.createElement("span");
        number.className = "folder-line";
        number.textContent = "L" + entry.line;
        const snippet = document.createElement("span");
        snippet.className = "folder-snippet";
        showExcerpt(snippet, entry.excerpt, input.value.trim());
        button.append(number, snippet);
      }
      button.title = entry.path + (entry.line ? " · Line " + entry.line + "\n" + entry.excerpt : "");
      button.setAttribute("aria-label", entry.directory ? "Folder " + entry.name :
        entry.line ? entry.name + ", line " + entry.line + ", " + entry.excerpt : entry.name);
      button.addEventListener("click", () => visit(entry));
      button.addEventListener("focus", () => {
        rows[selected].tabIndex = -1;
        selected = index;
        button.tabIndex = 0;
      });
      return button;
    }

    function render(result, query) {
      const {folder, entries, skipped, truncated} = result;
      title.textContent = children.at(-1) || (folder && folder.split(/[\\/]/).pop()) || folder || "Files";
      title.title = folder || "";
      up.hidden = !children.length;
      reset.hidden = !chosen || !currentPath();
      input.hidden = refresh.hidden = !folder;
      $("folder-empty").hidden = !!folder;
      selected = 0;
      rows = entries.map(row);
      list.replaceChildren(...rows);
      list.scrollTop = 0;
      const n = rows.length;
      const unit = query ? "matching line" : "item";
      let summary = query ? "No matching text." : "No Markdown or text files.";
      if (n) summary = n + " " + unit + (n === 1 ? "" : "s");
      if (!folder) summary = "";
      status.textContent = [summary, skipped ? skipped + " skipped" : "", truncated ? "Limit reached" : ""].filter(Boolean).join(" · ");
    }

    async function load(delay = 0) {
      cancel();
      if (!visible) return;
      const query = input.value.trim(), request = generation;
      rows = [];
      list.replaceChildren();
      status.textContent = query ? "Searching…" : "Loading…";
      if (delay) {
        timer = setTimeout(() => load(), delay);
        return;
      }
      pending = request;
      try {
        const result = await invoke("folder_contents", {children:[...children], query, request});
        if (request === generation) render(result, query);
      } catch (error) {
        if (request !== generation) return;
        title.textContent = children.at(-1) || "Files";
        title.title = "";
        up.hidden = !children.length;
        reset.hidden = !chosen || !currentPath();
        status.textContent = String(error);
      } finally {
        if (pending === request) pending = null;
      }
    }

    function focus() {
      if (input.hidden) $("folder-start").focus();
      else { input.focus(); input.select(); }
    }

    async function pick(useDocument = false) {
      if (!await invoke("choose_folder", {reset:useDocument})) return false;
      chosen = !useDocument;
      children = [];
      input.value = "";
      return true;
    }

    async function changeFolder(reset) {
      if (await pick(reset)) {
        await load();
        if (visible) focus();
      }
    }

    input.addEventListener("input", () => load(input.value.trim() ? 250 : 0));
    input.addEventListener("keydown", event => {
      if (event.isComposing || !["ArrowDown", "Enter"].includes(event.key)) return;
      event.preventDefault();
      if (event.key === "Enter") rows[0]?.click();
      else focusRow(0);
    });
    list.addEventListener("keydown", event => {
      const index = {ArrowDown:selected + 1, ArrowUp:selected - 1, Home:0, End:rows.length - 1}[event.key];
      if (index === undefined) return;
      event.preventDefault();
      if (index < 0) input.focus();
      else focusRow(index);
    });
    up.addEventListener("click", () => {
      children.pop();
      input.value = "";
      input.focus();
      return load();
    });
    refresh.addEventListener("click", () => load());
    for (const button of [choose, $("folder-start"), reset]) {
      button.addEventListener("click", () => changeFolder(button === reset).catch(onError));
    }

    function pathChanged() {
      if (currentPath() === documentPath) return;
      documentPath = currentPath();
      if (!chosen) { children = []; input.value = ""; }
      if (visible) return load();
    }

    return {
      pick, pathChanged, focus,
      show() {
        visible = true;
        documentPath = currentPath();
        input.hidden = !chosen && !documentPath;
        $("folder-empty").hidden = !input.hidden;
        focus();
        return load();
      },
      hide() {
        visible = false;
        cancel();
        rows = [];
        list.replaceChildren();
      },
    };
  }
  return {rank, createFiles};
})();
