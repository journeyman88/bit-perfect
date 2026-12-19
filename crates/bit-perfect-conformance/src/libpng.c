// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

// Calls to libpng. They are in C because libpng reports errors with longjmp,
// which must not cross Rust code.
//
// Everything that changes after setjmp is in the structure of the caller:
// local variables could lose their value.

#include <png.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Keep equal to the structure in libpng.rs.
typedef struct {
    uint32_t width;
    uint32_t height;
    uint32_t channels;
    uint32_t bit_depth;
    // The samples after decoding, the file after encoding. From malloc.
    uint8_t *data;
    size_t length;
    size_t capacity;
    // What is left to read.
    const uint8_t *input;
    size_t input_length;
    char message[256];
} bp_png;

// Warnings are errors too: a good file gives none.
static void on_error(png_structp png, png_const_charp message) {
    bp_png *state = png_get_error_ptr(png);
    snprintf(state->message, sizeof state->message, "%s", message);
    longjmp(png_jmpbuf(png), 1);
}

static void on_read(png_structp png, png_bytep output, size_t length) {
    bp_png *state = png_get_io_ptr(png);
    if (length > state->input_length) {
        png_error(png, "the file is cut");
    }
    memcpy(output, state->input, length);
    state->input += length;
    state->input_length -= length;
}

static void on_write(png_structp png, png_bytep bytes, size_t length) {
    bp_png *state = png_get_io_ptr(png);
    if (length > state->capacity - state->length) {
        size_t capacity = 2 * state->capacity + length;
        uint8_t *data = realloc(state->data, capacity);
        if (data == NULL) {
            png_error(png, "out of memory");
        }
        state->data = data;
        state->capacity = capacity;
    }
    memcpy(state->data + state->length, bytes, length);
    state->length += length;
}

static void on_flush(png_structp png) {
    (void)png;
}

// Decodes state->input to 8 or 16 bits per sample, big-endian, without
// palettes. Returns 0 if it succeeds.
int bp_png_decode(bp_png *state) {
    png_structp png = png_create_read_struct(PNG_LIBPNG_VER_STRING, state, on_error, on_error);
    png_infop info = png == NULL ? NULL : png_create_info_struct(png);
    if (info == NULL) {
        png_destroy_read_struct(&png, NULL, NULL);
        return 1;
    }
    if (setjmp(png_jmpbuf(png))) {
        png_destroy_read_struct(&png, &info, NULL);
        return 1;
    }
    png_set_read_fn(png, state, on_read);
    png_read_info(png, info);
    png_set_expand(png);
    int passes = png_set_interlace_handling(png);
    png_read_update_info(png, info);
    state->width = png_get_image_width(png, info);
    state->height = png_get_image_height(png, info);
    state->channels = png_get_channels(png, info);
    state->bit_depth = png_get_bit_depth(png, info);
    size_t row = png_get_rowbytes(png, info);
    state->length = row * state->height;
    state->data = malloc(state->length);
    if (state->data == NULL) {
        png_error(png, "out of memory");
    }
    for (int pass = 0; pass < passes; pass++) {
        for (uint32_t y = 0; y < state->height; y++) {
            png_read_row(png, state->data + row * y, NULL);
        }
    }
    png_read_end(png, info);
    png_destroy_read_struct(&png, &info, NULL);
    return 0;
}

// Encodes the samples in state->input, big-endian, trying every filter for
// each row. Returns 0 if it succeeds.
int bp_png_encode(bp_png *state, int level) {
    static const int COLOR_TYPES[] = {
        PNG_COLOR_TYPE_GRAY,
        PNG_COLOR_TYPE_GRAY_ALPHA,
        PNG_COLOR_TYPE_RGB,
        PNG_COLOR_TYPE_RGB_ALPHA,
    };
    png_structp png = png_create_write_struct(PNG_LIBPNG_VER_STRING, state, on_error, on_error);
    png_infop info = png == NULL ? NULL : png_create_info_struct(png);
    if (info == NULL) {
        png_destroy_write_struct(&png, NULL);
        return 1;
    }
    if (setjmp(png_jmpbuf(png))) {
        png_destroy_write_struct(&png, &info);
        return 1;
    }
    png_set_write_fn(png, state, on_write, on_flush);
    png_set_IHDR(png, info, state->width, state->height, (int)state->bit_depth,
                 COLOR_TYPES[state->channels - 1], PNG_INTERLACE_NONE,
                 PNG_COMPRESSION_TYPE_DEFAULT, PNG_FILTER_TYPE_DEFAULT);
    png_set_compression_level(png, level);
    png_set_filter(png, PNG_FILTER_TYPE_BASE, PNG_ALL_FILTERS);
    png_write_info(png, info);
    size_t row = png_get_rowbytes(png, info);
    for (uint32_t y = 0; y < state->height; y++) {
        png_write_row(png, state->input + row * y);
    }
    png_write_end(png, info);
    png_destroy_write_struct(&png, &info);
    return 0;
}

void bp_png_free(bp_png *state) {
    free(state->data);
    state->data = NULL;
}
