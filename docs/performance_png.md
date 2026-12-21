# Performance of the PNG encoder

Compared with libpng, the `png` crate and oxipng.

## How it was measured

- An AMD Ryzen AI 7 350, with 8 cores and 16 threads, running Linux.
- From memory to memory: the time goes from the pixels to the whole file, both in memory.
  Reading the images is not part of it, nor is giving the pixels the form that another
  library takes. For oxipng, which takes a PNG file, the time starts from an
  uncompressed one, in memory too.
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

<!-- table PNG all -->
71 images, 83.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 70.7 | 6.81 | 43.1 | 302.2 | 0.275 |
| bit-perfect, effort 8 | 70.8 | 6.83 | 18.4 | 116.6 | 0.712 |
| oxipng 10.2, level 6 | 71.0 | 6.84 | 80.8 | 266.3 | 0.312 |
| bit-perfect, effort 7 | 71.0 | 6.84 | 8.28 | 44.4 | 1.87 |
| bit-perfect, effort 6 | 71.1 | 6.85 | 6.19 | 32.9 | 2.53 |
| oxipng 10.2, level 4 | 71.2 | 6.86 | 36.2 | 55.7 | 1.49 |
| oxipng 10.2, level 2 | 71.6 | 6.90 | 19.4 | 25.9 | 3.20 |
| bit-perfect, effort 5 | 71.6 | 6.90 | 4.86 | 25.2 | 3.29 |
| bit-perfect, effort 4 | 73.5 | 7.08 | 2.11 | 12.0 | 6.93 |
| bit-perfect, effort 3 | 73.7 | 7.10 | 2.01 | 10.7 | 7.72 |
| bit-perfect, effort 2 | 74.0 | 7.13 | 0.830 | 4.40 | 18.9 |
| bit-perfect, effort 1 | 74.4 | 7.17 | 0.763 | 4.11 | 20.2 |
| bit-perfect, effort 0 | 74.8 | 7.21 | 0.651 | 3.01 | 27.6 |
| libpng 1.6.50, level 9 | 79.2 | 7.63 | – | 52.8 | 1.57 |
| png 0.18, level 9, adaptive filters | 79.2 | 7.63 | – | 50.4 | 1.65 |
| libpng 1.6.50, level 6 | 80.2 | 7.73 | – | 12.4 | 6.67 |
| libpng 1.6.50, level 1 | 86.9 | 8.37 | – | 2.82 | 29.4 |
| png 0.18, fastest, adaptive filters | 89.1 | 8.58 | – | 0.285 | 290.9 |

<!-- end -->

## By kind of image

### Graphics

Screenshots, diagrams, icons and cut-outs.

<!-- table PNG kind graphics -->
21 images, 28.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 6.87 | 1.94 | 11.0 | 73.4 | 0.387 |
| oxipng 10.2, level 6 | 6.91 | 1.95 | 17.6 | 78.8 | 0.360 |
| oxipng 10.2, level 4 | 6.92 | 1.95 | 9.13 | 12.4 | 2.29 |
| bit-perfect, effort 8 | 6.92 | 1.95 | 5.17 | 30.9 | 0.920 |
| bit-perfect, effort 7 | 6.96 | 1.96 | 1.85 | 9.43 | 3.01 |
| bit-perfect, effort 6 | 6.98 | 1.97 | 1.42 | 7.00 | 4.06 |
| oxipng 10.2, level 2 | 6.99 | 1.97 | 4.54 | 5.72 | 4.97 |
| bit-perfect, effort 5 | 7.05 | 1.99 | 1.07 | 5.34 | 5.32 |
| bit-perfect, effort 4 | 7.24 | 2.04 | 0.360 | 1.79 | 15.9 |
| bit-perfect, effort 3 | 7.26 | 2.05 | 0.386 | 1.66 | 17.1 |
| bit-perfect, effort 2 | 7.51 | 2.12 | 0.158 | 0.726 | 39.1 |
| bit-perfect, effort 1 | 7.62 | 2.15 | 0.152 | 0.713 | 39.9 |
| bit-perfect, effort 0 | 7.71 | 2.17 | 0.134 | 0.507 | 56.0 |
| png 0.18, level 9, adaptive filters | 8.24 | 2.32 | – | 5.44 | 5.22 |
| libpng 1.6.50, level 9 | 8.48 | 2.39 | – | 5.92 | 4.80 |
| libpng 1.6.50, level 6 | 8.63 | 2.43 | – | 1.34 | 21.2 |
| libpng 1.6.50, level 1 | 9.58 | 2.70 | – | 0.577 | 49.2 |
| png 0.18, fastest, adaptive filters | 10.2 | 2.87 | – | 0.053 | 532.7 |

<!-- end -->

### Paintings

Digital paintings, the images that the preset `Picture` is for.

<!-- table PNG kind painting -->
11 images, 26.3 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 24.7 | 7.51 | 17.3 | 135.3 | 0.194 |
| bit-perfect, effort 8 | 24.7 | 7.52 | 6.48 | 48.5 | 0.542 |
| oxipng 10.2, level 6 | 24.8 | 7.55 | 32.9 | 104.4 | 0.252 |
| bit-perfect, effort 7 | 24.8 | 7.55 | 2.82 | 18.5 | 1.42 |
| oxipng 10.2, level 4 | 24.8 | 7.56 | 14.5 | 23.3 | 1.13 |
| bit-perfect, effort 6 | 24.9 | 7.57 | 2.16 | 13.9 | 1.89 |
| oxipng 10.2, level 2 | 25.0 | 7.61 | 8.28 | 11.0 | 2.40 |
| bit-perfect, effort 5 | 25.1 | 7.63 | 1.62 | 10.1 | 2.60 |
| bit-perfect, effort 4 | 25.7 | 7.82 | 0.832 | 5.61 | 4.68 |
| bit-perfect, effort 3 | 25.7 | 7.84 | 0.752 | 4.77 | 5.51 |
| bit-perfect, effort 1 | 25.8 | 7.85 | 0.268 | 1.73 | 15.2 |
| bit-perfect, effort 0 | 25.8 | 7.85 | 0.228 | 1.24 | 21.1 |
| bit-perfect, effort 2 | 25.8 | 7.85 | 0.299 | 1.92 | 13.7 |
| libpng 1.6.50, level 9 | 27.8 | 8.47 | – | 34.3 | 0.766 |
| libpng 1.6.50, level 6 | 28.4 | 8.66 | – | 6.17 | 4.26 |
| png 0.18, level 9, adaptive filters | 28.5 | 8.68 | – | 33.7 | 0.779 |
| png 0.18, fastest, adaptive filters | 30.7 | 9.34 | – | 0.123 | 212.8 |
| libpng 1.6.50, level 1 | 32.8 | 9.98 | – | 1.03 | 25.4 |

<!-- end -->

### Photographs

With 8 bits per sample.

<!-- table PNG kind photo -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 21.5 | 13.25 | 6.12 | 41.2 | 0.315 |
| bit-perfect, effort 8 | 21.5 | 13.25 | 2.74 | 16.2 | 0.804 |
| bit-perfect, effort 7 | 21.5 | 13.26 | 1.64 | 8.13 | 1.60 |
| bit-perfect, effort 6 | 21.5 | 13.27 | 1.18 | 5.90 | 2.20 |
| oxipng 10.2, level 6 | 21.5 | 13.27 | 15.2 | 34.9 | 0.373 |
| bit-perfect, effort 5 | 21.6 | 13.33 | 0.996 | 4.97 | 2.61 |
| oxipng 10.2, level 4 | 21.7 | 13.34 | 5.54 | 9.40 | 1.38 |
| oxipng 10.2, level 2 | 21.7 | 13.39 | 2.99 | 4.43 | 2.93 |
| bit-perfect, effort 4 | 22.3 | 13.72 | 0.468 | 2.52 | 5.16 |
| bit-perfect, effort 3 | 22.3 | 13.74 | 0.440 | 2.36 | 5.50 |
| bit-perfect, effort 2 | 22.3 | 13.76 | 0.185 | 0.942 | 13.8 |
| bit-perfect, effort 1 | 22.5 | 13.85 | 0.161 | 0.853 | 15.2 |
| bit-perfect, effort 0 | 22.7 | 13.96 | 0.140 | 0.656 | 19.8 |
| png 0.18, level 9, adaptive filters | 23.0 | 14.16 | – | 4.07 | 3.19 |
| libpng 1.6.50, level 9 | 23.2 | 14.27 | – | 4.73 | 2.75 |
| libpng 1.6.50, level 6 | 23.3 | 14.33 | – | 2.67 | 4.87 |
| libpng 1.6.50, level 1 | 23.7 | 14.59 | – | 0.591 | 22.0 |
| png 0.18, fastest, adaptive filters | 26.0 | 15.98 | – | 0.052 | 250.7 |

<!-- end -->

### Scans

Old books, engravings and maps.

<!-- table PNG kind scan -->
8 images, 7.85 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 6.33 | 6.45 | 3.83 | 24.2 | 0.325 |
| bit-perfect, effort 8 | 6.34 | 6.46 | 1.74 | 9.70 | 0.809 |
| oxipng 10.2, level 6 | 6.35 | 6.48 | 5.96 | 21.0 | 0.374 |
| bit-perfect, effort 7 | 6.36 | 6.49 | 0.805 | 3.45 | 2.27 |
| bit-perfect, effort 6 | 6.37 | 6.49 | 0.549 | 2.49 | 3.15 |
| oxipng 10.2, level 4 | 6.43 | 6.56 | 2.96 | 4.49 | 1.75 |
| bit-perfect, effort 5 | 6.43 | 6.56 | 0.446 | 1.89 | 4.15 |
| oxipng 10.2, level 2 | 6.46 | 6.59 | 1.54 | 2.08 | 3.78 |
| bit-perfect, effort 4 | 6.75 | 6.88 | 0.148 | 0.685 | 11.5 |
| bit-perfect, effort 3 | 6.78 | 6.91 | 0.143 | 0.661 | 11.9 |
| bit-perfect, effort 2 | 6.81 | 6.95 | 0.063 | 0.283 | 27.8 |
| bit-perfect, effort 1 | 6.90 | 7.03 | 0.064 | 0.275 | 28.5 |
| bit-perfect, effort 0 | 7.00 | 7.14 | 0.051 | 0.207 | 38.0 |
| png 0.18, level 9, adaptive filters | 7.17 | 7.31 | – | 3.64 | 2.16 |
| libpng 1.6.50, level 9 | 7.75 | 7.90 | – | 3.82 | 2.06 |
| libpng 1.6.50, level 1 | 7.77 | 7.92 | – | 0.230 | 34.1 |
| libpng 1.6.50, level 6 | 7.84 | 8.00 | – | 0.854 | 9.19 |
| png 0.18, fastest, adaptive filters | 9.02 | 9.20 | – | 0.024 | 332.7 |

<!-- end -->

### Textures

From video games.

<!-- table PNG kind texture -->
12 images, 5.15 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 4.10 | 6.37 | 3.76 | 22.2 | 0.232 |
| bit-perfect, effort 8 | 4.12 | 6.39 | 1.64 | 8.40 | 0.613 |
| oxipng 10.2, level 6 | 4.12 | 6.40 | 5.89 | 21.1 | 0.244 |
| oxipng 10.2, level 4 | 4.13 | 6.41 | 2.93 | 4.25 | 1.21 |
| bit-perfect, effort 7 | 4.13 | 6.42 | 0.781 | 3.02 | 1.71 |
| bit-perfect, effort 6 | 4.14 | 6.43 | 0.591 | 2.28 | 2.26 |
| oxipng 10.2, level 2 | 4.14 | 6.43 | 1.47 | 1.91 | 2.70 |
| bit-perfect, effort 5 | 4.18 | 6.49 | 0.467 | 1.75 | 2.95 |
| bit-perfect, effort 4 | 4.28 | 6.65 | 0.180 | 0.795 | 6.48 |
| bit-perfect, effort 3 | 4.31 | 6.69 | 0.166 | 0.715 | 7.21 |
| bit-perfect, effort 1 | 4.32 | 6.70 | 0.070 | 0.296 | 17.4 |
| bit-perfect, effort 2 | 4.32 | 6.71 | 0.072 | 0.299 | 17.2 |
| bit-perfect, effort 0 | 4.33 | 6.72 | 0.053 | 0.206 | 25.0 |
| libpng 1.6.50, level 9 | 4.62 | 7.18 | – | 3.19 | 1.62 |
| libpng 1.6.50, level 6 | 4.68 | 7.26 | – | 0.904 | 5.70 |
| png 0.18, level 9, adaptive filters | 4.79 | 7.43 | – | 3.02 | 1.71 |
| png 0.18, fastest, adaptive filters | 5.07 | 7.87 | – | 0.019 | 275.7 |
| libpng 1.6.50, level 1 | 5.41 | 8.41 | – | 0.185 | 27.9 |

<!-- end -->

### Presets

The real images of each kind with each preset, at effort 5 and with one thread; `photo16`
are the photographs with 16 bits per sample.

<!-- table PNG presets 5 -->
| Images | Generic | Photo | Picture | Graphics |
|---|---|---|---|---|
| graphics | 7.05 MB, 5.34 s | 7.15 MB, 4.52 s | 7.16 MB, 4.59 s | 7.04 MB, 5.41 s |
| painting | 25.1 MB, 10.1 s | 25.1 MB, 8.01 s | 25.0 MB, 8.25 s | 25.0 MB, 10.5 s |
| photo | 21.6 MB, 4.97 s | 21.6 MB, 3.81 s | 21.7 MB, 3.96 s | 21.7 MB, 5.32 s |
| photo16 | 7.24 MB, 1.15 s | 7.24 MB, 0.846 s | 7.24 MB, 0.821 s | 7.24 MB, 1.19 s |
| scan | 6.43 MB, 1.89 s | 6.43 MB, 1.51 s | 6.48 MB, 1.59 s | 6.48 MB, 1.94 s |
| texture | 4.18 MB, 1.75 s | 4.19 MB, 1.39 s | 4.18 MB, 1.42 s | 4.18 MB, 1.83 s |

<!-- end -->

## By property

An image can have several of these properties, and be in several tables.

### Transparency

Real images with pixels that are not opaque.

<!-- table PNG alpha -->
16 images, 11.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 6.92 | 4.86 | 7.82 | 51.7 | 0.221 |
| bit-perfect, effort 8 | 6.94 | 4.87 | 3.32 | 19.9 | 0.574 |
| oxipng 10.2, level 6 | 6.95 | 4.88 | 12.6 | 48.9 | 0.233 |
| oxipng 10.2, level 4 | 6.97 | 4.89 | 6.16 | 8.71 | 1.31 |
| bit-perfect, effort 7 | 6.97 | 4.89 | 1.30 | 6.41 | 1.78 |
| bit-perfect, effort 6 | 6.98 | 4.90 | 1.00 | 4.83 | 2.36 |
| oxipng 10.2, level 2 | 6.99 | 4.91 | 3.14 | 4.02 | 2.84 |
| bit-perfect, effort 5 | 7.06 | 4.95 | 0.730 | 3.58 | 3.18 |
| bit-perfect, effort 4 | 7.25 | 5.09 | 0.280 | 1.49 | 7.66 |
| bit-perfect, effort 3 | 7.29 | 5.11 | 0.279 | 1.33 | 8.56 |
| bit-perfect, effort 1 | 7.34 | 5.15 | 0.109 | 0.550 | 20.7 |
| bit-perfect, effort 2 | 7.35 | 5.16 | 0.113 | 0.558 | 20.4 |
| libpng 1.6.50, level 9 | 7.36 | 5.17 | – | 5.40 | 2.11 |
| bit-perfect, effort 0 | 7.37 | 5.18 | 0.091 | 0.386 | 29.5 |
| libpng 1.6.50, level 6 | 7.49 | 5.26 | – | 1.29 | 8.84 |
| png 0.18, level 9, adaptive filters | 7.62 | 5.35 | – | 5.15 | 2.21 |
| png 0.18, fastest, adaptive filters | 7.94 | 5.57 | – | 0.035 | 328.5 |
| libpng 1.6.50, level 1 | 8.76 | 6.15 | – | 0.344 | 33.1 |

<!-- end -->

### Gray

Few real images are gray, and some of them have 16 bits:

<!-- table PNG gray -->
5 images, 4.07 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 3.71 | 7.29 | 1.51 | 7.69 | 0.530 |
| bit-perfect, effort 8 | 3.71 | 7.29 | 0.770 | 3.39 | 1.20 |
| bit-perfect, effort 7 | 3.72 | 7.31 | 0.439 | 1.56 | 2.61 |
| bit-perfect, effort 6 | 3.72 | 7.31 | 0.289 | 1.05 | 3.88 |
| oxipng 10.2, level 6 | 3.73 | 7.32 | 1.97 | 6.25 | 0.651 |
| oxipng 10.2, level 4 | 3.73 | 7.32 | 0.972 | 1.64 | 2.49 |
| oxipng 10.2, level 2 | 3.73 | 7.33 | 0.546 | 0.811 | 5.02 |
| bit-perfect, effort 5 | 3.74 | 7.35 | 0.243 | 0.835 | 4.88 |
| bit-perfect, effort 4 | 3.80 | 7.46 | 0.079 | 0.321 | 12.7 |
| libpng 1.6.50, level 9 | 3.80 | 7.47 | – | 1.01 | 4.02 |
| bit-perfect, effort 1 | 3.81 | 7.49 | 0.036 | 0.145 | 28.1 |
| bit-perfect, effort 3 | 3.81 | 7.49 | 0.076 | 0.318 | 12.8 |
| libpng 1.6.50, level 6 | 3.83 | 7.52 | – | 0.238 | 17.1 |
| bit-perfect, effort 2 | 3.83 | 7.52 | 0.035 | 0.126 | 32.4 |
| bit-perfect, effort 0 | 3.85 | 7.55 | 0.027 | 0.106 | 38.3 |
| png 0.18, level 9, adaptive filters | 3.87 | 7.60 | – | 0.959 | 4.25 |
| libpng 1.6.50, level 1 | 4.07 | 7.99 | – | 0.111 | 36.6 |
| png 0.18, fastest, adaptive filters | 4.22 | 8.28 | – | 0.010 | 420.8 |

<!-- end -->

So here are also the photographs with 8 bits made gray:

<!-- table PNG kind gray -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 7.87 | 4.85 | 3.02 | 12.9 | 1.00 |
| bit-perfect, effort 8 | 7.88 | 4.85 | 2.12 | 7.36 | 1.76 |
| bit-perfect, effort 7 | 7.88 | 4.86 | 1.71 | 5.40 | 2.41 |
| bit-perfect, effort 6 | 7.89 | 4.86 | 0.961 | 3.13 | 4.15 |
| bit-perfect, effort 1 | 7.89 | 4.86 | 0.106 | 0.394 | 32.9 |
| bit-perfect, effort 5 | 7.89 | 4.86 | 0.862 | 2.82 | 4.60 |
| bit-perfect, effort 0 | 7.90 | 4.87 | 0.078 | 0.289 | 44.9 |
| oxipng 10.2, level 6 | 7.90 | 4.87 | 4.65 | 12.1 | 1.07 |
| oxipng 10.2, level 4 | 7.91 | 4.87 | 2.39 | 4.50 | 2.89 |
| oxipng 10.2, level 2 | 7.91 | 4.87 | 1.38 | 2.27 | 5.72 |
| bit-perfect, effort 4 | 7.92 | 4.88 | 0.284 | 1.06 | 12.3 |
| bit-perfect, effort 3 | 7.93 | 4.88 | 0.257 | 0.962 | 13.5 |
| bit-perfect, effort 2 | 7.93 | 4.88 | 0.105 | 0.386 | 33.7 |
| libpng 1.6.50, level 9 | 7.99 | 4.92 | – | 1.35 | 9.62 |
| libpng 1.6.50, level 6 | 8.00 | 4.93 | – | 0.787 | 16.5 |
| png 0.18, level 9, adaptive filters | 8.36 | 5.15 | – | 1.13 | 11.5 |
| png 0.18, fastest, adaptive filters | 8.63 | 5.32 | – | 0.017 | 742.8 |
| libpng 1.6.50, level 1 | 8.74 | 5.38 | – | 0.233 | 55.7 |

<!-- end -->

### At most 256 colors

The real ones are few and small, or gray:

<!-- table PNG few-colors -->
5 images, 1.94 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 0.834 | 3.44 | 0.796 | 3.12 | 0.622 |
| bit-perfect, effort 8 | 0.835 | 3.44 | 0.430 | 1.44 | 1.35 |
| bit-perfect, effort 7 | 0.837 | 3.45 | 0.258 | 0.679 | 2.86 |
| bit-perfect, effort 6 | 0.839 | 3.46 | 0.137 | 0.396 | 4.90 |
| oxipng 10.2, level 6 | 0.842 | 3.47 | 0.800 | 2.87 | 0.677 |
| oxipng 10.2, level 4 | 0.842 | 3.47 | 0.483 | 0.734 | 2.65 |
| oxipng 10.2, level 2 | 0.844 | 3.47 | 0.272 | 0.379 | 5.13 |
| bit-perfect, effort 5 | 0.844 | 3.47 | 0.120 | 0.311 | 6.25 |
| bit-perfect, effort 4 | 0.867 | 3.57 | 0.025 | 0.077 | 25.3 |
| bit-perfect, effort 1 | 0.867 | 3.57 | 0.016 | 0.041 | 47.4 |
| bit-perfect, effort 3 | 0.868 | 3.58 | 0.023 | 0.077 | 25.3 |
| bit-perfect, effort 2 | 0.871 | 3.59 | 0.013 | 0.033 | 58.2 |
| bit-perfect, effort 0 | 0.878 | 3.62 | 0.011 | 0.028 | 70.6 |
| libpng 1.6.50, level 9 | 0.981 | 4.04 | – | 0.251 | 7.73 |
| libpng 1.6.50, level 6 | 0.991 | 4.08 | – | 0.063 | 30.6 |
| png 0.18, level 9, adaptive filters | 1.00 | 4.13 | – | 0.233 | 8.32 |
| libpng 1.6.50, level 1 | 1.06 | 4.36 | – | 0.030 | 65.6 |
| png 0.18, fastest, adaptive filters | 1.09 | 4.48 | – | 0.003 | 652.7 |

<!-- end -->

The opaque graphics reduced to 256 colors, without dithering:

<!-- table PNG kind palette -->
9 images, 22.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 1.23 | 0.45 | 4.38 | 27.1 | 0.811 |
| oxipng 10.2, level 6 | 1.23 | 0.45 | 5.43 | 25.6 | 0.858 |
| oxipng 10.2, level 4 | 1.23 | 0.45 | 3.50 | 4.47 | 4.92 |
| bit-perfect, effort 8 | 1.23 | 0.45 | 2.16 | 12.0 | 1.83 |
| oxipng 10.2, level 2 | 1.24 | 0.45 | 1.65 | 1.94 | 11.3 |
| bit-perfect, effort 7 | 1.25 | 0.45 | 1.04 | 5.11 | 4.30 |
| bit-perfect, effort 6 | 1.25 | 0.45 | 0.608 | 3.00 | 7.33 |
| bit-perfect, effort 5 | 1.28 | 0.46 | 0.513 | 2.49 | 8.85 |
| bit-perfect, effort 4 | 1.33 | 0.49 | 0.038 | 0.163 | 134.5 |
| bit-perfect, effort 3 | 1.34 | 0.49 | 0.041 | 0.152 | 145.0 |
| bit-perfect, effort 2 | 1.35 | 0.49 | 0.035 | 0.148 | 148.8 |
| bit-perfect, effort 1 | 1.38 | 0.50 | 0.034 | 0.140 | 156.9 |
| bit-perfect, effort 0 | 1.43 | 0.52 | 0.034 | 0.127 | 173.6 |
| png 0.18, level 9, adaptive filters | 3.63 | 1.32 | – | 2.12 | 10.4 |
| libpng 1.6.50, level 9 | 3.76 | 1.37 | – | 2.30 | 9.56 |
| libpng 1.6.50, level 6 | 3.84 | 1.40 | – | 0.448 | 49.1 |
| libpng 1.6.50, level 1 | 4.08 | 1.48 | – | 0.303 | 72.6 |
| png 0.18, fastest, adaptive filters | 5.55 | 2.02 | – | 0.029 | 753.7 |

<!-- end -->

### 16 bits per sample

Two scenes, each in color and in gray: too few to draw general conclusions.

<!-- table PNG 16-bit -->
4 images, 2.36 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 7.23 | 24.53 | 1.12 | 5.96 | 0.396 |
| bit-perfect, effort 8 | 7.24 | 24.54 | 0.614 | 2.98 | 0.791 |
| bit-perfect, effort 7 | 7.24 | 24.54 | 0.390 | 1.86 | 1.27 |
| bit-perfect, effort 6 | 7.24 | 24.55 | 0.284 | 1.27 | 1.85 |
| oxipng 10.2, level 6 | 7.24 | 24.55 | 3.24 | 6.16 | 0.383 |
| oxipng 10.2, level 4 | 7.24 | 24.55 | 1.06 | 1.85 | 1.28 |
| bit-perfect, effort 5 | 7.24 | 24.55 | 0.258 | 1.15 | 2.05 |
| oxipng 10.2, level 2 | 7.24 | 24.55 | 0.526 | 0.835 | 2.83 |
| bit-perfect, effort 4 | 7.25 | 24.60 | 0.124 | 0.589 | 4.01 |
| bit-perfect, effort 3 | 7.26 | 24.60 | 0.122 | 0.585 | 4.03 |
| bit-perfect, effort 2 | 7.26 | 24.61 | 0.053 | 0.227 | 10.4 |
| bit-perfect, effort 1 | 7.27 | 24.66 | 0.049 | 0.243 | 9.69 |
| bit-perfect, effort 0 | 7.32 | 24.83 | 0.044 | 0.187 | 12.6 |
| libpng 1.6.50, level 9 | 7.35 | 24.94 | – | 0.818 | 2.88 |
| libpng 1.6.50, level 6 | 7.35 | 24.94 | – | 0.514 | 4.59 |
| png 0.18, level 9, adaptive filters | 7.55 | 25.59 | – | 0.493 | 4.79 |
| libpng 1.6.50, level 1 | 7.67 | 26.02 | – | 0.207 | 11.4 |
| png 0.18, fastest, adaptive filters | 8.18 | 27.72 | – | 0.015 | 161.8 |

<!-- end -->

### 12 bits per sample

PNG has no such depth, so these samples are stored with 16 bits. The images are those with
16 bits, without the lowest four. How the 12 bits are placed among the 16 changes the size.
Scaled to the whole range, with the highest bits repeated in the lowest:

<!-- table PNG kind 12bit -->
4 images, 2.36 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 5.57 | 18.88 | 1.45 | 9.58 | 0.246 |
| bit-perfect, effort 8 | 5.57 | 18.89 | 0.657 | 3.76 | 0.627 |
| bit-perfect, effort 6 | 5.58 | 18.93 | 0.291 | 1.40 | 1.69 |
| bit-perfect, effort 7 | 5.59 | 18.94 | 0.395 | 1.95 | 1.21 |
| bit-perfect, effort 5 | 5.59 | 18.96 | 0.254 | 1.22 | 1.93 |
| oxipng 10.2, level 6 | 5.59 | 18.97 | 3.84 | 8.21 | 0.287 |
| oxipng 10.2, level 4 | 5.60 | 18.99 | 1.37 | 2.32 | 1.02 |
| oxipng 10.2, level 2 | 5.61 | 19.02 | 0.689 | 1.05 | 2.25 |
| bit-perfect, effort 4 | 5.69 | 19.30 | 0.112 | 0.615 | 3.84 |
| bit-perfect, effort 3 | 5.70 | 19.32 | 0.111 | 0.594 | 3.97 |
| bit-perfect, effort 2 | 5.71 | 19.36 | 0.047 | 0.237 | 9.96 |
| bit-perfect, effort 1 | 5.73 | 19.43 | 0.042 | 0.212 | 11.1 |
| png 0.18, level 9, adaptive filters | 5.99 | 20.31 | – | 2.48 | 0.953 |
| bit-perfect, effort 0 | 5.99 | 20.32 | 0.037 | 0.179 | 13.2 |
| libpng 1.6.50, level 9 | 6.00 | 20.36 | – | 3.55 | 0.664 |
| libpng 1.6.50, level 6 | 6.02 | 20.41 | – | 1.77 | 1.33 |
| libpng 1.6.50, level 1 | 6.31 | 21.41 | – | 0.198 | 11.9 |
| png 0.18, fastest, adaptive filters | 8.09 | 27.45 | – | 0.015 | 155.8 |

<!-- end -->

As numbers from 0 to 4095:

<!-- table PNG kind 12bitlow -->
4 images, 2.36 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 5.23 | 17.73 | 1.31 | 7.61 | 0.310 |
| bit-perfect, effort 8 | 5.23 | 17.74 | 0.633 | 3.31 | 0.712 |
| bit-perfect, effort 7 | 5.24 | 17.78 | 0.399 | 1.93 | 1.22 |
| bit-perfect, effort 6 | 5.24 | 17.78 | 0.280 | 1.36 | 1.73 |
| oxipng 10.2, level 6 | 5.25 | 17.79 | 3.34 | 7.43 | 0.317 |
| bit-perfect, effort 5 | 5.25 | 17.79 | 0.253 | 1.19 | 1.98 |
| oxipng 10.2, level 4 | 5.27 | 17.86 | 1.28 | 2.14 | 1.10 |
| oxipng 10.2, level 2 | 5.30 | 17.96 | 0.617 | 0.957 | 2.47 |
| bit-perfect, effort 4 | 5.31 | 18.01 | 0.120 | 0.654 | 3.61 |
| bit-perfect, effort 3 | 5.31 | 18.01 | 0.115 | 0.610 | 3.87 |
| bit-perfect, effort 1 | 5.32 | 18.04 | 0.046 | 0.242 | 9.77 |
| bit-perfect, effort 2 | 5.32 | 18.04 | 0.051 | 0.241 | 9.80 |
| bit-perfect, effort 0 | 5.32 | 18.05 | 0.037 | 0.179 | 13.2 |
| libpng 1.6.50, level 9 | 5.41 | 18.34 | – | 2.43 | 0.972 |
| libpng 1.6.50, level 6 | 5.43 | 18.40 | – | 0.942 | 2.50 |
| png 0.18, level 9, adaptive filters | 5.54 | 18.79 | – | 1.60 | 1.48 |
| libpng 1.6.50, level 1 | 5.82 | 19.73 | – | 0.152 | 15.6 |
| png 0.18, fastest, adaptive filters | 5.91 | 20.05 | – | 0.017 | 142.6 |

<!-- end -->
