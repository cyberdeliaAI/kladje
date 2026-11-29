// The C entry point of Kladje's renderer, built with the `quicklook` feature.
#include <stddef.h>
#include <stdint.h>

uint8_t *_Nullable kladje_quick_look(const char *_Nonnull path, size_t *_Nonnull length);
void kladje_quick_look_free(uint8_t *_Nullable pointer, size_t length);
