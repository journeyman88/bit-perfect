// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

// Compiles the reference implementation of QOI.

#define QOI_IMPLEMENTATION
#define QOI_NO_STDIO
#include "qoi.h"

// What the functions above return comes from malloc.
void bp_qoi_free(void *data) {
    free(data);
}
