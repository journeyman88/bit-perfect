# Performance of the WebP encoder

Compared with libwebp, and with our PNG encoder. The images that need 16 bits are left
out, because WebP cannot store them.

## How it was measured

- An AMD Ryzen AI 7 350, with 8 cores and 16 threads, running Linux.
- From memory to memory: the time goes from the pixels to the whole file, both in memory.
  Reading the images is not part of it, nor is giving the pixels the form that another
  library takes. For libwebp it includes the copy of the file out of its own memory.
- Each image is encoded alone, one after the other, and the times are added up.
- With 16 threads everything is measured twice, and the shortest time of each image counts.
  This is a laptop, and the speed of its processor under full load changes from one moment to
  another: the same measurement with 16 threads took up to 40% longer than at its fastest.
  Small differences in that column mean nothing. The times with one thread are much steadier.
- A dash marks the encoders that use only one thread.
- The rows are in order of size; with the same size, of time with one thread.
- MB are millions of bytes.

The [real images](tuning-images.md) are 71. The tables say which images they use, and
the derived ones are never in the totals of the real ones. [`CONTRIBUTING.md`](../CONTRIBUTING.md)
tells how to repeat the measurements and write these tables again.

## All the images

<!-- table WebP all -->
67 images, 80.7 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 47.6 | 4.72 | 84.1 | 407.7 | 0.198 |
| bit-perfect, effort 8 | 47.7 | 4.73 | 44.1 | 197.8 | 0.408 |
| bit-perfect, effort 7 | 47.9 | 4.75 | 28.6 | 122.0 | 0.661 |
| bit-perfect, effort 6 | 48.1 | 4.77 | 22.3 | 98.8 | 0.817 |
| bit-perfect, effort 5 | 48.3 | 4.79 | 14.5 | 56.9 | 1.42 |
| libwebp 1.6, lossless level 9 | 48.9 | 4.85 | – | 327.5 | 0.246 |
| bit-perfect, effort 4 | 49.4 | 4.90 | 8.20 | 26.7 | 3.02 |
| libwebp 1.6, lossless level 6 | 50.0 | 4.95 | – | 16.0 | 5.04 |
| libwebp 1.6, lossless level 3 | 50.2 | 4.98 | – | 11.7 | 6.87 |
| bit-perfect, effort 3 | 50.6 | 5.01 | 6.56 | 19.9 | 4.05 |
| libwebp 1.6, lossless level 1 | 52.1 | 5.17 | – | 5.99 | 13.5 |
| bit-perfect, effort 2 | 53.9 | 5.35 | 2.55 | 6.16 | 13.1 |
| bit-perfect, effort 1 | 54.2 | 5.37 | 2.37 | 5.07 | 15.9 |
| bit-perfect, effort 0 | 54.7 | 5.43 | 1.99 | 3.14 | 25.7 |
| libwebp 1.6, lossless level 0 | 60.9 | 6.04 | – | 1.37 | 58.9 |
| bit-perfect PNG, effort 9 | 63.5 | 6.29 | 41.9 | 296.2 | 0.272 |
| bit-perfect PNG, effort 5 | 64.4 | 6.38 | 4.60 | 24.1 | 3.35 |

<!-- end -->

## By kind of image

### Graphics

Screenshots, diagrams, icons and cut-outs.

<!-- table WebP kind graphics -->
21 images, 28.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 4.26 | 1.20 | 27.7 | 133.1 | 0.213 |
| bit-perfect, effort 8 | 4.27 | 1.20 | 11.0 | 48.4 | 0.587 |
| bit-perfect, effort 7 | 4.31 | 1.21 | 6.74 | 28.5 | 0.995 |
| bit-perfect, effort 6 | 4.35 | 1.22 | 5.40 | 24.1 | 1.18 |
| libwebp 1.6, lossless level 9 | 4.35 | 1.23 | – | 47.7 | 0.596 |
| bit-perfect, effort 5 | 4.35 | 1.23 | 3.47 | 13.5 | 2.11 |
| bit-perfect, effort 4 | 4.53 | 1.28 | 1.93 | 6.47 | 4.39 |
| libwebp 1.6, lossless level 6 | 4.62 | 1.30 | – | 2.83 | 10.0 |
| bit-perfect, effort 3 | 4.75 | 1.34 | 1.63 | 5.15 | 5.51 |
| libwebp 1.6, lossless level 3 | 4.76 | 1.34 | – | 2.08 | 13.6 |
| bit-perfect, effort 2 | 5.22 | 1.47 | 0.625 | 1.60 | 17.7 |
| bit-perfect, effort 1 | 5.29 | 1.49 | 0.594 | 1.38 | 20.6 |
| libwebp 1.6, lossless level 1 | 5.35 | 1.51 | – | 1.06 | 26.8 |
| bit-perfect, effort 0 | 5.38 | 1.52 | 0.503 | 0.895 | 31.7 |
| bit-perfect PNG, effort 9 | 6.87 | 1.94 | 11.0 | 73.4 | 0.387 |
| bit-perfect PNG, effort 5 | 7.05 | 1.99 | 1.07 | 5.34 | 5.32 |
| libwebp 1.6, lossless level 0 | 9.35 | 2.63 | – | 0.315 | 90.2 |

<!-- end -->

### Paintings

Digital paintings, the images that the preset `Picture` is for.

<!-- table WebP kind painting -->
11 images, 26.3 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 19.2 | 5.84 | 26.3 | 130.7 | 0.201 |
| bit-perfect, effort 8 | 19.2 | 5.84 | 15.8 | 72.6 | 0.362 |
| bit-perfect, effort 7 | 19.3 | 5.88 | 10.3 | 45.4 | 0.578 |
| bit-perfect, effort 6 | 19.4 | 5.90 | 7.96 | 36.1 | 0.728 |
| bit-perfect, effort 5 | 19.5 | 5.93 | 5.10 | 20.8 | 1.26 |
| libwebp 1.6, lossless level 9 | 19.9 | 6.05 | – | 117.3 | 0.224 |
| bit-perfect, effort 4 | 19.9 | 6.06 | 2.96 | 10.0 | 2.63 |
| libwebp 1.6, lossless level 6 | 20.2 | 6.14 | – | 7.85 | 3.35 |
| libwebp 1.6, lossless level 3 | 20.2 | 6.16 | – | 5.76 | 4.56 |
| bit-perfect, effort 3 | 20.4 | 6.21 | 2.44 | 7.46 | 3.52 |
| libwebp 1.6, lossless level 1 | 21.0 | 6.38 | – | 3.20 | 8.22 |
| bit-perfect, effort 2 | 21.9 | 6.65 | 0.963 | 2.38 | 11.1 |
| bit-perfect, effort 1 | 22.0 | 6.69 | 0.893 | 1.89 | 13.9 |
| bit-perfect, effort 0 | 22.2 | 6.75 | 0.754 | 1.18 | 22.2 |
| libwebp 1.6, lossless level 0 | 23.6 | 7.19 | – | 0.593 | 44.3 |
| bit-perfect PNG, effort 9 | 24.7 | 7.51 | 17.3 | 135.3 | 0.194 |
| bit-perfect PNG, effort 5 | 25.1 | 7.63 | 1.62 | 10.1 | 2.60 |

<!-- end -->

### Photographs

With 8 bits per sample.

<!-- table WebP kind photo -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 16.2 | 9.98 | 15.7 | 74.5 | 0.174 |
| bit-perfect, effort 8 | 16.2 | 9.99 | 9.34 | 41.2 | 0.315 |
| bit-perfect, effort 7 | 16.2 | 10.01 | 6.27 | 25.7 | 0.505 |
| bit-perfect, effort 6 | 16.3 | 10.04 | 4.67 | 20.2 | 0.643 |
| bit-perfect, effort 5 | 16.4 | 10.08 | 3.12 | 12.0 | 1.08 |
| libwebp 1.6, lossless level 9 | 16.5 | 10.15 | – | 94.0 | 0.138 |
| bit-perfect, effort 4 | 16.7 | 10.27 | 1.76 | 5.35 | 2.43 |
| libwebp 1.6, lossless level 6 | 16.7 | 10.32 | – | 3.03 | 4.29 |
| libwebp 1.6, lossless level 3 | 16.8 | 10.33 | – | 2.23 | 5.82 |
| bit-perfect, effort 3 | 16.9 | 10.40 | 1.37 | 3.77 | 3.44 |
| libwebp 1.6, lossless level 1 | 17.1 | 10.55 | – | 1.01 | 12.9 |
| bit-perfect, effort 2 | 18.0 | 11.06 | 0.545 | 1.21 | 10.8 |
| bit-perfect, effort 1 | 18.0 | 11.10 | 0.498 | 0.994 | 13.1 |
| bit-perfect, effort 0 | 18.2 | 11.19 | 0.422 | 0.589 | 22.1 |
| libwebp 1.6, lossless level 0 | 18.4 | 11.35 | – | 0.259 | 50.1 |
| bit-perfect PNG, effort 9 | 21.5 | 13.25 | 6.12 | 41.2 | 0.315 |
| bit-perfect PNG, effort 5 | 21.6 | 13.33 | 0.996 | 4.97 | 2.61 |

<!-- end -->

### Scans

Old books, engravings and maps.

<!-- table WebP kind scan -->
8 images, 7.85 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 4.77 | 4.86 | 9.28 | 45.0 | 0.174 |
| bit-perfect, effort 8 | 4.78 | 4.87 | 4.95 | 22.8 | 0.344 |
| bit-perfect, effort 7 | 4.80 | 4.89 | 3.36 | 14.3 | 0.549 |
| bit-perfect, effort 6 | 4.80 | 4.89 | 2.73 | 12.1 | 0.649 |
| bit-perfect, effort 5 | 4.83 | 4.92 | 1.71 | 6.64 | 1.18 |
| libwebp 1.6, lossless level 9 | 4.95 | 5.04 | – | 40.8 | 0.192 |
| bit-perfect, effort 4 | 5.00 | 5.09 | 0.941 | 3.19 | 2.46 |
| libwebp 1.6, lossless level 6 | 5.08 | 5.18 | – | 1.26 | 6.21 |
| libwebp 1.6, lossless level 3 | 5.10 | 5.20 | – | 0.950 | 8.26 |
| bit-perfect, effort 3 | 5.12 | 5.22 | 0.703 | 2.36 | 3.33 |
| libwebp 1.6, lossless level 1 | 5.26 | 5.36 | – | 0.429 | 18.3 |
| bit-perfect, effort 2 | 5.33 | 5.43 | 0.256 | 0.608 | 12.9 |
| bit-perfect, effort 1 | 5.35 | 5.45 | 0.232 | 0.497 | 15.8 |
| bit-perfect, effort 0 | 5.39 | 5.50 | 0.192 | 0.295 | 26.6 |
| libwebp 1.6, lossless level 0 | 5.54 | 5.65 | – | 0.134 | 58.7 |
| bit-perfect PNG, effort 9 | 6.33 | 6.45 | 3.83 | 24.2 | 0.325 |
| bit-perfect PNG, effort 5 | 6.43 | 6.56 | 0.446 | 1.89 | 4.15 |

<!-- end -->

### Textures

From video games.

<!-- table WebP kind texture -->
12 images, 5.15 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 8 | 3.23 | 5.01 | 2.93 | 12.8 | 0.403 |
| bit-perfect, effort 9 | 3.23 | 5.02 | 5.21 | 24.3 | 0.212 |
| bit-perfect, effort 7 | 3.24 | 5.02 | 1.99 | 8.07 | 0.639 |
| libwebp 1.6, lossless level 9 | 3.24 | 5.03 | – | 27.8 | 0.186 |
| bit-perfect, effort 6 | 3.26 | 5.07 | 1.50 | 6.22 | 0.828 |
| bit-perfect, effort 5 | 3.27 | 5.07 | 1.08 | 3.85 | 1.34 |
| libwebp 1.6, lossless level 6 | 3.34 | 5.18 | – | 1.03 | 5.01 |
| libwebp 1.6, lossless level 3 | 3.34 | 5.19 | – | 0.720 | 7.15 |
| bit-perfect, effort 4 | 3.34 | 5.19 | 0.605 | 1.71 | 3.02 |
| bit-perfect, effort 3 | 3.40 | 5.28 | 0.421 | 1.19 | 4.32 |
| libwebp 1.6, lossless level 1 | 3.41 | 5.30 | – | 0.299 | 17.3 |
| bit-perfect, effort 2 | 3.54 | 5.50 | 0.164 | 0.370 | 13.9 |
| bit-perfect, effort 1 | 3.56 | 5.53 | 0.155 | 0.315 | 16.3 |
| bit-perfect, effort 0 | 3.65 | 5.66 | 0.124 | 0.181 | 28.5 |
| libwebp 1.6, lossless level 0 | 3.93 | 6.11 | – | 0.069 | 74.7 |
| bit-perfect PNG, effort 9 | 4.10 | 6.37 | 3.76 | 22.2 | 0.232 |
| bit-perfect PNG, effort 5 | 4.18 | 6.49 | 0.467 | 1.75 | 2.95 |

<!-- end -->

### Presets

The real images of each kind with each preset, at effort 5 and with one thread.

<!-- table WebP presets 5 -->
| Images | Generic | Photo | Picture | Graphics |
|---|---|---|---|---|
| graphics | 4.35 MB, 13.5 s | 4.55 MB, 28.4 s | 4.55 MB, 28.5 s | 4.35 MB, 13.3 s |
| painting | 19.5 MB, 20.8 s | 19.4 MB, 41.6 s | 19.4 MB, 41.6 s | 19.5 MB, 20.8 s |
| photo | 16.4 MB, 12.0 s | 16.3 MB, 24.1 s | 16.3 MB, 24.1 s | 16.4 MB, 12.0 s |
| scan | 4.83 MB, 6.64 s | 4.90 MB, 12.6 s | 4.90 MB, 12.6 s | 4.83 MB, 6.75 s |
| texture | 3.27 MB, 3.85 s | 3.26 MB, 7.78 s | 3.26 MB, 7.79 s | 3.27 MB, 3.82 s |

<!-- end -->

## By property

An image can have several of these properties, and be in several tables.

### Transparency

Real images with pixels that are not opaque.

<!-- table WebP alpha -->
16 images, 11.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 5.10 | 3.58 | 11.0 | 54.5 | 0.209 |
| bit-perfect, effort 8 | 5.11 | 3.59 | 5.92 | 26.3 | 0.433 |
| bit-perfect, effort 7 | 5.14 | 3.61 | 3.99 | 16.8 | 0.679 |
| bit-perfect, effort 6 | 5.19 | 3.65 | 3.00 | 13.2 | 0.862 |
| bit-perfect, effort 5 | 5.21 | 3.66 | 2.05 | 7.64 | 1.49 |
| libwebp 1.6, lossless level 9 | 5.23 | 3.67 | – | 40.0 | 0.285 |
| bit-perfect, effort 4 | 5.49 | 3.85 | 1.16 | 3.51 | 3.25 |
| libwebp 1.6, lossless level 6 | 5.54 | 3.89 | – | 2.06 | 5.55 |
| libwebp 1.6, lossless level 3 | 5.56 | 3.90 | – | 1.52 | 7.48 |
| bit-perfect, effort 3 | 5.69 | 3.99 | 0.891 | 2.57 | 4.43 |
| libwebp 1.6, lossless level 1 | 5.72 | 4.02 | – | 0.689 | 16.6 |
| bit-perfect, effort 2 | 5.99 | 4.21 | 0.362 | 0.841 | 13.6 |
| bit-perfect, effort 1 | 6.04 | 4.24 | 0.334 | 0.703 | 16.2 |
| bit-perfect, effort 0 | 6.17 | 4.33 | 0.255 | 0.416 | 27.4 |
| libwebp 1.6, lossless level 0 | 6.80 | 4.77 | – | 0.152 | 75.2 |
| bit-perfect PNG, effort 9 | 6.92 | 4.86 | 7.82 | 51.7 | 0.221 |
| bit-perfect PNG, effort 5 | 7.06 | 4.95 | 0.730 | 3.58 | 3.18 |

<!-- end -->

### Gray

Few real images are gray:

<!-- table WebP gray -->
3 images, 2.89 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 1.59 | 4.39 | 2.81 | 13.8 | 0.209 |
| bit-perfect, effort 8 | 1.60 | 4.41 | 1.95 | 9.08 | 0.319 |
| bit-perfect, effort 7 | 1.60 | 4.42 | 1.23 | 5.16 | 0.560 |
| bit-perfect, effort 6 | 1.60 | 4.42 | 1.05 | 4.54 | 0.638 |
| bit-perfect, effort 5 | 1.61 | 4.46 | 0.728 | 2.80 | 1.03 |
| libwebp 1.6, lossless level 9 | 1.67 | 4.61 | – | 15.4 | 0.188 |
| bit-perfect, effort 4 | 1.73 | 4.78 | 0.418 | 1.52 | 1.90 |
| libwebp 1.6, lossless level 6 | 1.78 | 4.93 | – | 0.350 | 8.26 |
| bit-perfect, effort 3 | 1.79 | 4.96 | 0.316 | 1.18 | 2.46 |
| libwebp 1.6, lossless level 3 | 1.80 | 4.98 | – | 0.240 | 12.1 |
| bit-perfect PNG, effort 9 | 1.83 | 5.05 | 1.22 | 6.44 | 0.449 |
| bit-perfect PNG, effort 5 | 1.86 | 5.14 | 0.156 | 0.562 | 5.15 |
| libwebp 1.6, lossless level 1 | 1.86 | 5.15 | – | 0.127 | 22.7 |
| bit-perfect, effort 2 | 1.86 | 5.15 | 0.099 | 0.227 | 12.8 |
| bit-perfect, effort 1 | 1.87 | 5.18 | 0.089 | 0.177 | 16.4 |
| bit-perfect, effort 0 | 1.89 | 5.23 | 0.074 | 0.111 | 26.0 |
| libwebp 1.6, lossless level 0 | 1.96 | 5.42 | – | 0.059 | 49.4 |

<!-- end -->

So here are also the photographs with 8 bits made gray:

<!-- table WebP kind gray -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 7.35 | 4.53 | 14.5 | 72.5 | 0.179 |
| bit-perfect, effort 8 | 7.36 | 4.53 | 10.2 | 47.8 | 0.272 |
| bit-perfect, effort 7 | 7.36 | 4.53 | 6.39 | 27.1 | 0.479 |
| bit-perfect, effort 6 | 7.39 | 4.55 | 5.41 | 23.9 | 0.543 |
| bit-perfect, effort 5 | 7.41 | 4.56 | 3.88 | 15.3 | 0.847 |
| libwebp 1.6, lossless level 9 | 7.46 | 4.59 | – | 76.9 | 0.169 |
| bit-perfect, effort 4 | 7.49 | 4.61 | 2.14 | 7.69 | 1.69 |
| libwebp 1.6, lossless level 6 | 7.56 | 4.66 | – | 2.61 | 4.97 |
| libwebp 1.6, lossless level 3 | 7.61 | 4.69 | – | 1.16 | 11.2 |
| bit-perfect, effort 3 | 7.62 | 4.69 | 1.67 | 6.22 | 2.09 |
| libwebp 1.6, lossless level 1 | 7.75 | 4.78 | – | 0.676 | 19.2 |
| bit-perfect PNG, effort 9 | 7.87 | 4.85 | 3.02 | 12.9 | 1.00 |
| bit-perfect PNG, effort 5 | 7.89 | 4.86 | 0.862 | 2.82 | 4.60 |
| bit-perfect, effort 2 | 10.4 | 6.40 | 0.466 | 0.948 | 13.7 |
| bit-perfect, effort 1 | 10.7 | 6.56 | 0.370 | 0.652 | 19.9 |
| libwebp 1.6, lossless level 0 | 10.9 | 6.70 | – | 0.353 | 36.8 |
| bit-perfect, effort 0 | 11.0 | 6.76 | 0.345 | 0.539 | 24.1 |

<!-- end -->

### At most 256 colors

The real ones are few and small, or gray:

<!-- table WebP few-colors -->
5 images, 1.94 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 0.790 | 3.25 | 2.04 | 9.82 | 0.198 |
| bit-perfect, effort 8 | 0.793 | 3.26 | 1.43 | 6.57 | 0.295 |
| bit-perfect, effort 7 | 0.794 | 3.27 | 0.866 | 3.50 | 0.555 |
| bit-perfect, effort 6 | 0.794 | 3.27 | 0.739 | 3.13 | 0.621 |
| bit-perfect, effort 5 | 0.797 | 3.28 | 0.517 | 2.06 | 0.944 |
| libwebp 1.6, lossless level 9 | 0.808 | 3.33 | – | 14.5 | 0.134 |
| bit-perfect, effort 4 | 0.814 | 3.35 | 0.291 | 1.09 | 1.79 |
| libwebp 1.6, lossless level 6 | 0.820 | 3.38 | – | 0.155 | 12.5 |
| libwebp 1.6, lossless level 3 | 0.829 | 3.42 | – | 0.093 | 20.8 |
| bit-perfect PNG, effort 9 | 0.834 | 3.44 | 0.796 | 3.12 | 0.622 |
| bit-perfect, effort 3 | 0.837 | 3.45 | 0.228 | 0.875 | 2.22 |
| bit-perfect PNG, effort 5 | 0.844 | 3.47 | 0.120 | 0.311 | 6.25 |
| libwebp 1.6, lossless level 1 | 0.855 | 3.52 | – | 0.049 | 40.0 |
| bit-perfect, effort 2 | 0.881 | 3.63 | 0.049 | 0.107 | 18.2 |
| bit-perfect, effort 0 | 0.881 | 3.63 | 0.042 | 0.059 | 33.0 |
| bit-perfect, effort 1 | 0.882 | 3.63 | 0.045 | 0.079 | 24.6 |
| libwebp 1.6, lossless level 0 | 0.915 | 3.77 | – | 0.035 | 55.4 |

<!-- end -->

The opaque graphics reduced to 256 colors, without dithering:

<!-- table WebP kind palette -->
9 images, 22.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 0.875 | 0.32 | 24.1 | 113.2 | 0.194 |
| bit-perfect, effort 8 | 0.888 | 0.32 | 10.8 | 48.0 | 0.458 |
| bit-perfect, effort 7 | 0.888 | 0.32 | 5.58 | 24.1 | 0.911 |
| bit-perfect, effort 6 | 0.893 | 0.32 | 5.00 | 21.9 | 1.01 |
| bit-perfect, effort 5 | 0.904 | 0.33 | 3.38 | 13.8 | 1.59 |
| libwebp 1.6, lossless level 9 | 0.911 | 0.33 | – | 29.6 | 0.744 |
| bit-perfect, effort 4 | 0.929 | 0.34 | 2.01 | 7.69 | 2.86 |
| libwebp 1.6, lossless level 6 | 0.980 | 0.36 | – | 0.649 | 33.9 |
| bit-perfect, effort 3 | 1.04 | 0.38 | 1.73 | 6.70 | 3.28 |
| bit-perfect, effort 2 | 1.06 | 0.39 | 0.312 | 0.669 | 32.9 |
| libwebp 1.6, lossless level 3 | 1.07 | 0.39 | – | 0.562 | 39.1 |
| bit-perfect, effort 1 | 1.10 | 0.40 | 0.289 | 0.513 | 42.8 |
| bit-perfect, effort 0 | 1.19 | 0.43 | 0.281 | 0.437 | 50.4 |
| bit-perfect PNG, effort 9 | 1.23 | 0.45 | 4.38 | 27.1 | 0.811 |
| bit-perfect PNG, effort 5 | 1.28 | 0.46 | 0.513 | 2.49 | 8.85 |
| libwebp 1.6, lossless level 1 | 1.32 | 0.48 | – | 0.264 | 83.2 |
| libwebp 1.6, lossless level 0 | 2.22 | 0.81 | – | 0.223 | 98.7 |

<!-- end -->
