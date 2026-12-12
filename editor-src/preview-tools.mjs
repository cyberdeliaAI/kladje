// Dialogs edit a private draft or display an already rendered diagram image.
export function tableGrid(get) {
  const dialog = get("table-grid"), cells = get("grid-cells");
  const rowMenu = get("grid-row"), columnMenu = get("grid-column");
  const pageSize = 25;
  let draft, current, dirty, firstRow;
  const syncActions = () => {
    const allowed = draft.actions();
    for (const menu of [rowMenu, columnMenu]) {
      for (const option of menu.options) option.disabled = !!option.value && !allowed.includes(option.value);
      menu.selectedIndex = 0;
    }
  };
  function render() {
    const { rows, columns, row, column } = draft.model;
    firstRow = 1 + Math.floor(Math.max(0, row - 1) / pageSize) * pageSize;
    const end = Math.min(rows.length, firstRow + pageSize);
    const head = document.createElement("thead"), body = document.createElement("tbody");
    let selected;
    function appendRow(index) {
      const tr = (index ? body : head).insertRow();
      for (let col = 0; col < columns; col++) {
        const cell = document.createElement(index ? "td" : "th");
        const input = document.createElement("input");
        input.type = "text";
        input.value = rows[index].cells[col] ?? "";
        input.setAttribute("aria-label", (index ? "Row " + index : "Header") + ", column " + (col + 1));
        input.addEventListener("focus", () => { draft.select(index, col); syncActions(); });
        input.addEventListener("input", () => { draft.setCell(index, col, input.value); dirty = true; });
        if (row === index && column === col) selected = input;
        cell.append(input);
        tr.append(cell);
      }
    }
    appendRow(0);
    for (let index = firstRow; index < end; index++) appendRow(index);
    cells.replaceChildren(head, body);
    get("grid-pager").hidden = rows.length <= pageSize + 1;
    get("grid-prev").disabled = firstRow === 1;
    get("grid-next").disabled = end === rows.length;
    get("grid-range").textContent = firstRow + "–" + (end - 1) + " of " + (rows.length - 1);
    syncActions();
    selected?.focus();
  }
  for (const menu of [rowMenu, columnMenu]) {
    menu.addEventListener("change", () => {
      if (!draft || !draft.actions().includes(menu.value)) return;
      draft.change(menu.value);
      dirty = true;
      render();
    });
  }
  for (const [id, delta] of [["grid-prev", -pageSize], ["grid-next", pageSize]]) {
    get(id).addEventListener("click", () => { draft.select(firstRow + delta, draft.model.column); render(); });
  }
  function apply() {
    if (!dialog.open || !draft) return false;
    if (dirty && (!current() || !draft.apply())) {
      const error = get("grid-error");
      error.textContent = "The source has changed. Reopen the table to edit the current version.";
      error.hidden = false;
      return false;
    }
    dialog.close();
    return true;
  }
  get("grid-apply").addEventListener("click", apply);
  get("grid-cancel").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    draft = current = null;
    cells.replaceChildren();
  });
  return {
    get hasEdits() { return dialog.open && dirty; },
    apply,
    open(table, isCurrent) {
      draft = table;
      current = isCurrent;
      dirty = false;
      get("grid-error").hidden = true;
      dialog.showModal();
      render();
    },
  };
}

export function diagramViewer(get) {
  const dialog = get("diagram-viewer"), viewport = get("diagram-viewport"), image = get("diagram-detail");
  let width, height, scale, fitMode, drag;
  function zoom(next, fit) {
    const before = scale || 1;
    const x = (viewport.scrollLeft + viewport.clientWidth / 2) / before;
    const y = (viewport.scrollTop + viewport.clientHeight / 2) / before;
    scale = next;
    fitMode = fit;
    image.style.width = Math.max(1, Math.round(width * scale)) + "px";
    image.style.height = Math.max(1, Math.round(height * scale)) + "px";
    viewport.scrollLeft = fit ? 0 : x * scale - viewport.clientWidth / 2;
    viewport.scrollTop = fit ? 0 : y * scale - viewport.clientHeight / 2;
    get("diagram-scale").textContent = Math.round(scale * 100) + "%";
    get("diagram-in").disabled = scale >= 8;
    get("diagram-out").disabled = scale <= .05;
  }
  function fit() {
    if (dialog.open) zoom(Math.min(1, viewport.clientWidth / width, viewport.clientHeight / height), true);
  }
  new ResizeObserver(() => { if (fitMode) fit(); }).observe(viewport);
  get("diagram-in").addEventListener("click", () => zoom(Math.min(8, scale * 1.5), false));
  get("diagram-out").addEventListener("click", () => zoom(Math.max(.05, scale / 1.5), false));
  get("diagram-fit").addEventListener("click", fit);
  get("diagram-close").addEventListener("click", () => dialog.close());
  viewport.addEventListener("pointerdown", event => {
    if (event.pointerType !== "mouse" || event.button !== 0 || event.target !== image) return;
    viewport.setPointerCapture(event.pointerId);
    drag = { x: event.clientX, y: event.clientY, left: viewport.scrollLeft, top: viewport.scrollTop };
  });
  viewport.addEventListener("pointermove", event => {
    if (!drag) return;
    viewport.scrollLeft = drag.left + drag.x - event.clientX;
    viewport.scrollTop = drag.top + drag.y - event.clientY;
  });
  viewport.addEventListener("lostpointercapture", () => { drag = null; });
  dialog.addEventListener("close", () => { drag = null; fitMode = false; image.removeAttribute("src"); });
  return drawn => {
    width = drawn.width; height = drawn.height;
    image.src = drawn.src; image.alt = drawn.alt;
    dialog.showModal();
    fit();
    viewport.focus();
  };
}
