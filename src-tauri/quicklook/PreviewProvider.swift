// Kladje's Quick Look preview: Finder and the Quick Look panel show a Markdown
// file as Kladje renders it, using Kladje's own Rust renderer.
import Foundation
import QuickLookUI
import UniformTypeIdentifiers

final class PreviewProvider: QLPreviewProvider, QLPreviewingController {
    func providePreview(for request: QLFilePreviewRequest) async throws -> QLPreviewReply {
        let html = try request.fileURL.withUnsafeFileSystemRepresentation { path -> Data in
            guard let path else { throw CocoaError(.fileReadInvalidFileName) }
            var length = 0
            guard let bytes = kladje_quick_look(path, &length) else {
                throw CocoaError(.fileReadCorruptFile)
            }
            defer { kladje_quick_look_free(bytes, length) }
            return Data(bytes: bytes, count: length)
        }
        let title = request.fileURL.deletingPathExtension().lastPathComponent
        return QLPreviewReply(dataOfContentType: .html, contentSize: CGSize(width: 800, height: 900)) { reply in
            reply.stringEncoding = .utf8
            reply.title = title
            return html
        }
    }
}
