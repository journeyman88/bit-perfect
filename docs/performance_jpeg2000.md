# Performance of the JPEG 2000 encoder

Compared with OpenJPEG, and with our other encoders. WebP is only in the tables without
images of 16 bits, because it cannot store them.

## How it was measured

- An AMD Ryzen AI 7 350, with 8 cores and 16 threads, running Linux.
- From memory to memory: the time goes from the pixels to the whole file, both in memory.
  Reading the images is not part of it, nor is giving the pixels the form that another
  library takes. For OpenJPEG it includes a copy of the samples, because the library
  takes them for itself.
- OpenJPEG has lossless files with three settings: its defaults; with `bypass`, which skips
  the arithmetic coder where it gains little; and the smallest file of eight, with 5, 2, 1
  or 0 wavelet levels, with and without the color transform. It can use many threads, but
  here it uses one.
- Each image is encoded alone, one after the other, and the times are added up.
- With 16 threads everything is measured twice, and the shortest time of each image counts.
  This is a laptop, and the speed of its processor under full load changes from one moment to
  another: the same measurement with 16 threads took up to 40% longer than at its fastest.
  Small differences in that column mean nothing. The times with one thread are much steadier.
- A dash marks the encoders measured only with one thread.
- Efforts 3 and 4 do the same work, and so do 5 and 6.
- The rows are in order of size; with the same size, of time with one thread.
- MB are millions of bytes.

The [real images](tuning-images.md) are 71. The tables say which images they use, and
the derived ones are never in the totals of the real ones. [`CONTRIBUTING.md`](../CONTRIBUTING.md)
tells how to repeat the measurements and write these tables again.

## All the images

<!-- table JPEG 2000 all -->
71 images, 83.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 62.8 | 6.05 | 129.5 | 778.1 | 0.107 |
| bit-perfect, effort 8 | 62.8 | 6.05 | 60.0 | 459.5 | 0.181 |
| bit-perfect, effort 7 | 62.8 | 6.05 | 39.1 | 308.4 | 0.269 |
| bit-perfect, effort 6 | 63.0 | 6.07 | 13.3 | 102.7 | 0.808 |
| bit-perfect, effort 5 | 63.0 | 6.07 | 13.2 | 103.1 | 0.805 |
| bit-perfect, effort 3 | 63.1 | 6.08 | 11.0 | 86.2 | 0.963 |
| bit-perfect, effort 4 | 63.1 | 6.08 | 11.0 | 86.7 | 0.957 |
| bit-perfect, effort 2 | 64.3 | 6.19 | 5.34 | 40.4 | 2.05 |
| OpenJPEG 2.5, best of 8 settings | 64.7 | 6.23 | – | 78.3 | 1.06 |
| bit-perfect, effort 1 | 65.2 | 6.28 | 2.71 | 20.1 | 4.14 |
| bit-perfect, effort 0 | 66.7 | 6.42 | 1.67 | 10.8 | 7.71 |
| OpenJPEG 2.5, defaults | 66.8 | 6.43 | – | 8.95 | 9.28 |
| OpenJPEG 2.5, bypass | 68.9 | 6.64 | – | 7.20 | 11.5 |
| bit-perfect PNG, effort 9 | 70.7 | 6.81 | 43.1 | 302.2 | 0.275 |
| bit-perfect PNG, effort 5 | 71.6 | 6.90 | 4.86 | 25.2 | 3.29 |

<!-- end -->

## By kind of image

### Graphics

Screenshots, diagrams, icons and cut-outs.

<!-- table JPEG 2000 kind graphics -->
21 images, 28.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 4.26 | 1.20 | 27.7 | 133.1 | 0.213 |
| bit-perfect WebP, effort 5 | 4.35 | 1.23 | 3.47 | 13.5 | 2.11 |
| bit-perfect PNG, effort 9 | 6.87 | 1.94 | 11.0 | 73.4 | 0.387 |
| bit-perfect PNG, effort 5 | 7.05 | 1.99 | 1.07 | 5.34 | 5.32 |
| bit-perfect, effort 9 | 7.69 | 2.17 | 34.1 | 188.7 | 0.151 |
| bit-perfect, effort 8 | 7.71 | 2.17 | 15.2 | 111.1 | 0.256 |
| bit-perfect, effort 7 | 7.71 | 2.17 | 10.2 | 74.6 | 0.381 |
| bit-perfect, effort 6 | 7.79 | 2.19 | 3.46 | 24.9 | 1.14 |
| bit-perfect, effort 5 | 7.79 | 2.19 | 3.45 | 25.0 | 1.14 |
| bit-perfect, effort 3 | 7.80 | 2.20 | 2.84 | 20.6 | 1.38 |
| bit-perfect, effort 4 | 7.80 | 2.20 | 2.86 | 20.7 | 1.37 |
| bit-perfect, effort 2 | 7.94 | 2.24 | 1.24 | 8.62 | 3.30 |
| bit-perfect, effort 1 | 8.31 | 2.34 | 0.671 | 4.33 | 6.56 |
| OpenJPEG 2.5, best of 8 settings | 8.33 | 2.35 | – | 17.0 | 1.67 |
| bit-perfect, effort 0 | 9.53 | 2.68 | 0.462 | 2.21 | 12.9 |
| OpenJPEG 2.5, defaults | 9.53 | 2.68 | – | 1.72 | 16.5 |
| OpenJPEG 2.5, bypass | 10.7 | 3.02 | – | 1.45 | 19.6 |

<!-- end -->

### Paintings

Digital paintings, the images that the preset `Picture` is for.

<!-- table JPEG 2000 kind painting -->
11 images, 26.3 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 19.2 | 5.84 | 26.3 | 130.7 | 0.201 |
| bit-perfect WebP, effort 5 | 19.5 | 5.93 | 5.10 | 20.8 | 1.26 |
| bit-perfect, effort 9 | 23.2 | 7.05 | 43.0 | 263.1 | 0.100 |
| bit-perfect, effort 8 | 23.2 | 7.05 | 19.5 | 155.3 | 0.169 |
| bit-perfect, effort 7 | 23.2 | 7.05 | 12.9 | 104.1 | 0.253 |
| bit-perfect, effort 6 | 23.2 | 7.07 | 4.38 | 34.6 | 0.759 |
| bit-perfect, effort 5 | 23.2 | 7.07 | 4.35 | 34.7 | 0.758 |
| bit-perfect, effort 3 | 23.3 | 7.08 | 3.68 | 29.6 | 0.889 |
| bit-perfect, effort 4 | 23.3 | 7.08 | 3.69 | 29.7 | 0.886 |
| bit-perfect, effort 2 | 23.7 | 7.21 | 1.83 | 14.3 | 1.84 |
| OpenJPEG 2.5, best of 8 settings | 24.1 | 7.33 | – | 26.6 | 0.988 |
| bit-perfect, effort 0 | 24.2 | 7.36 | 0.567 | 3.86 | 6.81 |
| bit-perfect, effort 1 | 24.2 | 7.36 | 0.923 | 7.05 | 3.73 |
| OpenJPEG 2.5, defaults | 24.2 | 7.36 | – | 3.25 | 8.09 |
| bit-perfect PNG, effort 9 | 24.7 | 7.51 | 17.3 | 135.3 | 0.194 |
| OpenJPEG 2.5, bypass | 24.9 | 7.59 | – | 2.69 | 9.76 |
| bit-perfect PNG, effort 5 | 25.1 | 7.63 | 1.62 | 10.1 | 2.60 |

<!-- end -->

### Photographs

With 8 bits per sample.

<!-- table JPEG 2000 kind photo -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 16.2 | 9.98 | 15.7 | 74.5 | 0.174 |
| bit-perfect WebP, effort 5 | 16.4 | 10.08 | 3.12 | 12.0 | 1.08 |
| bit-perfect, effort 9 | 16.8 | 10.35 | 27.4 | 175.7 | 0.074 |
| bit-perfect, effort 8 | 16.8 | 10.35 | 12.9 | 104.0 | 0.125 |
| bit-perfect, effort 7 | 16.8 | 10.36 | 8.32 | 69.5 | 0.187 |
| bit-perfect, effort 6 | 16.8 | 10.36 | 2.81 | 23.2 | 0.561 |
| bit-perfect, effort 5 | 16.8 | 10.36 | 2.79 | 23.3 | 0.557 |
| bit-perfect, effort 3 | 16.8 | 10.36 | 2.37 | 19.9 | 0.652 |
| bit-perfect, effort 4 | 16.8 | 10.36 | 2.37 | 20.1 | 0.647 |
| OpenJPEG 2.5, best of 8 settings | 16.9 | 10.40 | – | 18.5 | 0.702 |
| bit-perfect, effort 2 | 16.9 | 10.43 | 1.11 | 8.95 | 1.45 |
| bit-perfect, effort 0 | 16.9 | 10.43 | 0.310 | 2.36 | 5.50 |
| bit-perfect, effort 1 | 16.9 | 10.43 | 0.543 | 4.40 | 2.95 |
| OpenJPEG 2.5, defaults | 16.9 | 10.43 | – | 2.07 | 6.27 |
| OpenJPEG 2.5, bypass | 16.9 | 10.43 | – | 1.68 | 7.71 |
| bit-perfect PNG, effort 9 | 21.5 | 13.25 | 6.12 | 41.2 | 0.315 |
| bit-perfect PNG, effort 5 | 21.6 | 13.33 | 0.996 | 4.97 | 2.61 |

<!-- end -->

### Scans

Old books, engravings and maps.

<!-- table JPEG 2000 kind scan -->
8 images, 7.85 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 4.77 | 4.86 | 9.28 | 45.0 | 0.174 |
| bit-perfect WebP, effort 5 | 4.83 | 4.92 | 1.71 | 6.64 | 1.18 |
| bit-perfect, effort 9 | 5.30 | 5.40 | 11.2 | 67.9 | 0.116 |
| bit-perfect, effort 8 | 5.31 | 5.41 | 5.47 | 40.3 | 0.195 |
| bit-perfect, effort 7 | 5.31 | 5.41 | 3.41 | 27.0 | 0.291 |
| bit-perfect, effort 6 | 5.32 | 5.43 | 1.19 | 9.02 | 0.870 |
| bit-perfect, effort 5 | 5.32 | 5.43 | 1.17 | 9.05 | 0.867 |
| bit-perfect, effort 2 | 5.34 | 5.45 | 0.472 | 3.56 | 2.21 |
| bit-perfect, effort 3 | 5.34 | 5.45 | 0.854 | 6.71 | 1.17 |
| bit-perfect, effort 4 | 5.34 | 5.45 | 0.856 | 6.79 | 1.16 |
| bit-perfect, effort 1 | 5.38 | 5.48 | 0.235 | 1.75 | 4.47 |
| OpenJPEG 2.5, best of 8 settings | 5.43 | 5.53 | – | 6.79 | 1.16 |
| bit-perfect, effort 0 | 5.60 | 5.70 | 0.141 | 0.976 | 8.04 |
| OpenJPEG 2.5, defaults | 5.60 | 5.71 | – | 0.725 | 10.8 |
| OpenJPEG 2.5, bypass | 5.73 | 5.84 | – | 0.566 | 13.9 |
| bit-perfect PNG, effort 9 | 6.33 | 6.45 | 3.83 | 24.2 | 0.325 |
| bit-perfect PNG, effort 5 | 6.43 | 6.56 | 0.446 | 1.89 | 4.15 |

<!-- end -->

### Textures

From video games.

<!-- table JPEG 2000 kind texture -->
12 images, 5.15 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 3.23 | 5.02 | 5.21 | 24.3 | 0.212 |
| bit-perfect WebP, effort 5 | 3.27 | 5.07 | 1.08 | 3.85 | 1.34 |
| bit-perfect, effort 9 | 3.69 | 5.73 | 8.47 | 49.1 | 0.105 |
| bit-perfect, effort 8 | 3.70 | 5.75 | 4.17 | 28.9 | 0.178 |
| bit-perfect, effort 7 | 3.70 | 5.75 | 2.65 | 19.9 | 0.259 |
| bit-perfect, effort 6 | 3.72 | 5.77 | 0.925 | 6.63 | 0.778 |
| bit-perfect, effort 5 | 3.72 | 5.77 | 0.915 | 6.67 | 0.772 |
| bit-perfect, effort 3 | 3.73 | 5.79 | 0.737 | 5.52 | 0.933 |
| bit-perfect, effort 4 | 3.73 | 5.79 | 0.742 | 5.55 | 0.929 |
| OpenJPEG 2.5, best of 8 settings | 3.85 | 5.97 | – | 4.83 | 1.07 |
| bit-perfect, effort 2 | 3.89 | 6.04 | 0.400 | 2.83 | 1.82 |
| bit-perfect, effort 1 | 3.92 | 6.08 | 0.200 | 1.40 | 3.68 |
| bit-perfect, effort 0 | 3.93 | 6.11 | 0.111 | 0.722 | 7.13 |
| OpenJPEG 2.5, defaults | 4.03 | 6.25 | – | 0.568 | 9.08 |
| bit-perfect PNG, effort 9 | 4.10 | 6.37 | 3.76 | 22.2 | 0.232 |
| bit-perfect PNG, effort 5 | 4.18 | 6.49 | 0.467 | 1.75 | 2.95 |
| OpenJPEG 2.5, bypass | 4.21 | 6.53 | – | 0.461 | 11.2 |

<!-- end -->

### Presets

A preset says what to try first, so it matters only at low efforts: at effort 5 every
preset gives the same files as `Generic`. These are the real images of each kind at effort
1, with one thread; `photo16` are the photographs with 16 bits per sample.

<!-- table JPEG 2000 presets 1 -->
| Images | Generic | Photo | Picture | Graphics |
|---|---|---|---|---|
| graphics | 8.31 MB, 4.33 s | 9.47 MB, 4.94 s | 7.94 MB, 8.74 s | 7.94 MB, 8.75 s |
| painting | 24.2 MB, 7.05 s | 24.1 MB, 7.96 s | 23.7 MB, 14.5 s | 23.7 MB, 14.4 s |
| photo | 16.9 MB, 4.40 s | 16.9 MB, 5.38 s | 16.9 MB, 9.02 s | 16.9 MB, 9.02 s |
| photo16 | 6.49 MB, 1.11 s | 6.13 MB, 1.10 s | 6.49 MB, 2.27 s | 6.49 MB, 2.28 s |
| scan | 5.38 MB, 1.75 s | 5.60 MB, 1.68 s | 5.34 MB, 3.59 s | 5.34 MB, 3.59 s |
| texture | 3.92 MB, 1.40 s | 3.89 MB, 1.34 s | 3.89 MB, 2.86 s | 3.89 MB, 2.87 s |

<!-- end -->

## By property

An image can have several of these properties, and be in several tables.

### Transparency

Real images with pixels that are not opaque.

<!-- table JPEG 2000 alpha -->
16 images, 11.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 5.10 | 3.58 | 11.0 | 54.5 | 0.209 |
| bit-perfect WebP, effort 5 | 5.21 | 3.66 | 2.05 | 7.64 | 1.49 |
| bit-perfect, effort 9 | 6.62 | 4.65 | 16.4 | 93.5 | 0.122 |
| bit-perfect, effort 8 | 6.63 | 4.66 | 7.68 | 55.1 | 0.207 |
| bit-perfect, effort 7 | 6.64 | 4.66 | 4.92 | 36.9 | 0.309 |
| bit-perfect, effort 6 | 6.67 | 4.68 | 1.67 | 12.3 | 0.925 |
| bit-perfect, effort 5 | 6.67 | 4.68 | 1.67 | 12.4 | 0.922 |
| bit-perfect, effort 3 | 6.68 | 4.69 | 1.38 | 10.2 | 1.11 |
| bit-perfect, effort 4 | 6.68 | 4.69 | 1.38 | 10.3 | 1.11 |
| bit-perfect, effort 2 | 6.78 | 4.76 | 0.756 | 5.51 | 2.07 |
| bit-perfect, effort 1 | 6.89 | 4.83 | 0.380 | 2.72 | 4.19 |
| bit-perfect PNG, effort 9 | 6.92 | 4.86 | 7.82 | 51.7 | 0.221 |
| OpenJPEG 2.5, best of 8 settings | 6.93 | 4.86 | – | 9.12 | 1.25 |
| bit-perfect, effort 0 | 7.05 | 4.95 | 0.216 | 1.31 | 8.73 |
| OpenJPEG 2.5, defaults | 7.05 | 4.95 | – | 1.05 | 10.8 |
| bit-perfect PNG, effort 5 | 7.06 | 4.95 | 0.730 | 3.58 | 3.18 |
| OpenJPEG 2.5, bypass | 7.53 | 5.28 | – | 0.852 | 13.4 |

<!-- end -->

### Gray

Few real images are gray, and some of them have 16 bits:

<!-- table JPEG 2000 gray -->
5 images, 4.07 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 3.57 | 7.02 | 4.35 | 26.9 | 0.151 |
| bit-perfect, effort 8 | 3.58 | 7.03 | 2.18 | 16.1 | 0.254 |
| bit-perfect, effort 7 | 3.58 | 7.03 | 1.36 | 10.8 | 0.379 |
| bit-perfect, effort 6 | 3.59 | 7.05 | 0.500 | 3.61 | 1.13 |
| bit-perfect, effort 5 | 3.59 | 7.05 | 0.494 | 3.64 | 1.12 |
| bit-perfect, effort 2 | 3.61 | 7.09 | 0.282 | 2.12 | 1.92 |
| bit-perfect, effort 3 | 3.61 | 7.09 | 0.284 | 2.12 | 1.92 |
| bit-perfect, effort 4 | 3.61 | 7.09 | 0.282 | 2.19 | 1.86 |
| bit-perfect, effort 1 | 3.64 | 7.14 | 0.138 | 1.05 | 3.89 |
| OpenJPEG 2.5, best of 8 settings | 3.69 | 7.24 | – | 3.18 | 1.28 |
| bit-perfect PNG, effort 9 | 3.71 | 7.29 | 1.51 | 7.69 | 0.530 |
| bit-perfect PNG, effort 5 | 3.74 | 7.35 | 0.243 | 0.835 | 4.88 |
| bit-perfect, effort 0 | 3.81 | 7.48 | 0.084 | 0.611 | 6.67 |
| OpenJPEG 2.5, defaults | 3.81 | 7.49 | – | 0.430 | 9.47 |
| OpenJPEG 2.5, bypass | 3.90 | 7.66 | – | 0.281 | 14.5 |

<!-- end -->

So here are also the photographs with 8 bits made gray:

<!-- table JPEG 2000 kind gray -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 7.35 | 4.53 | 14.5 | 72.5 | 0.179 |
| bit-perfect WebP, effort 5 | 7.41 | 4.56 | 3.88 | 15.3 | 0.847 |
| OpenJPEG 2.5, bypass | 7.60 | 4.68 | – | 0.667 | 19.5 |
| bit-perfect, effort 7 | 7.62 | 4.69 | 6.77 | 54.8 | 0.237 |
| bit-perfect, effort 8 | 7.62 | 4.69 | 13.2 | 82.1 | 0.158 |
| bit-perfect, effort 9 | 7.62 | 4.69 | 21.5 | 137.4 | 0.095 |
| bit-perfect, effort 6 | 7.63 | 4.70 | 2.53 | 18.4 | 0.706 |
| bit-perfect, effort 5 | 7.63 | 4.70 | 2.50 | 18.4 | 0.705 |
| OpenJPEG 2.5, best of 8 settings | 7.63 | 4.70 | – | 6.94 | 1.87 |
| bit-perfect, effort 2 | 7.63 | 4.70 | 0.973 | 7.47 | 1.74 |
| bit-perfect, effort 4 | 7.63 | 4.70 | 0.982 | 7.48 | 1.74 |
| bit-perfect, effort 3 | 7.63 | 4.70 | 0.980 | 7.61 | 1.71 |
| bit-perfect, effort 0 | 7.63 | 4.70 | 0.295 | 2.18 | 5.95 |
| bit-perfect, effort 1 | 7.63 | 4.70 | 0.493 | 3.70 | 3.51 |
| OpenJPEG 2.5, defaults | 7.63 | 4.70 | – | 0.902 | 14.4 |
| bit-perfect PNG, effort 9 | 7.87 | 4.85 | 3.02 | 12.9 | 1.00 |
| bit-perfect PNG, effort 5 | 7.89 | 4.86 | 0.862 | 2.82 | 4.60 |

<!-- end -->

### At most 256 colors

The real ones are few and small, or gray:

<!-- table JPEG 2000 few-colors -->
5 images, 1.94 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 0.790 | 3.25 | 2.04 | 9.82 | 0.198 |
| bit-perfect WebP, effort 5 | 0.797 | 3.28 | 0.517 | 2.06 | 0.944 |
| bit-perfect PNG, effort 9 | 0.834 | 3.44 | 0.796 | 3.12 | 0.622 |
| bit-perfect PNG, effort 5 | 0.844 | 3.47 | 0.120 | 0.311 | 6.25 |
| bit-perfect, effort 9 | 0.890 | 3.67 | 3.04 | 18.4 | 0.105 |
| bit-perfect, effort 8 | 0.895 | 3.69 | 1.54 | 11.0 | 0.177 |
| bit-perfect, effort 7 | 0.895 | 3.69 | 1.02 | 7.75 | 0.251 |
| bit-perfect, effort 6 | 0.900 | 3.71 | 0.398 | 2.60 | 0.746 |
| bit-perfect, effort 5 | 0.900 | 3.71 | 0.392 | 2.66 | 0.732 |
| bit-perfect, effort 2 | 0.924 | 3.80 | 0.152 | 1.04 | 1.87 |
| bit-perfect, effort 3 | 0.924 | 3.80 | 0.169 | 1.16 | 1.68 |
| bit-perfect, effort 4 | 0.924 | 3.80 | 0.168 | 1.20 | 1.62 |
| bit-perfect, effort 1 | 0.934 | 3.84 | 0.078 | 0.518 | 3.75 |
| bit-perfect, effort 0 | 0.964 | 3.97 | 0.049 | 0.304 | 6.39 |
| OpenJPEG 2.5, best of 8 settings | 1.01 | 4.15 | – | 1.01 | 1.92 |
| OpenJPEG 2.5, defaults | 1.06 | 4.35 | – | 0.133 | 14.6 |
| OpenJPEG 2.5, bypass | 1.10 | 4.53 | – | 0.100 | 19.4 |

<!-- end -->

The opaque graphics reduced to 256 colors, without dithering:

<!-- table JPEG 2000 kind palette -->
9 images, 22.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 9 | 0.875 | 0.32 | 24.1 | 113.2 | 0.194 |
| bit-perfect WebP, effort 5 | 0.904 | 0.33 | 3.38 | 13.8 | 1.59 |
| bit-perfect PNG, effort 9 | 1.23 | 0.45 | 4.38 | 27.1 | 0.811 |
| bit-perfect PNG, effort 5 | 1.28 | 0.46 | 0.513 | 2.49 | 8.85 |
| bit-perfect, effort 9 | 2.34 | 0.85 | 40.4 | 223.6 | 0.098 |
| bit-perfect, effort 8 | 2.35 | 0.85 | 21.2 | 132.7 | 0.166 |
| bit-perfect, effort 7 | 2.35 | 0.86 | 12.3 | 88.9 | 0.248 |
| bit-perfect, effort 6 | 2.38 | 0.87 | 4.30 | 29.7 | 0.740 |
| bit-perfect, effort 5 | 2.38 | 0.87 | 4.28 | 29.9 | 0.735 |
| bit-perfect, effort 2 | 2.66 | 0.97 | 1.40 | 9.48 | 2.32 |
| bit-perfect, effort 4 | 2.66 | 0.97 | 2.63 | 18.7 | 1.18 |
| bit-perfect, effort 3 | 2.66 | 0.97 | 2.62 | 18.7 | 1.18 |
| bit-perfect, effort 1 | 2.71 | 0.98 | 0.748 | 4.79 | 4.59 |
| bit-perfect, effort 0 | 3.71 | 1.35 | 0.450 | 2.55 | 8.64 |
| OpenJPEG 2.5, best of 8 settings | 5.20 | 1.89 | – | 11.7 | 1.88 |
| OpenJPEG 2.5, defaults | 7.39 | 2.69 | – | 1.28 | 17.1 |
| OpenJPEG 2.5, bypass | 8.36 | 3.04 | – | 1.08 | 20.4 |

<!-- end -->

### 16 bits per sample

Two scenes, each in color and in gray: too few to draw general conclusions.

<!-- table JPEG 2000 16-bit -->
4 images, 2.36 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 6.12 | 20.76 | 5.36 | 33.5 | 0.070 |
| bit-perfect, effort 7 | 6.12 | 20.76 | 1.64 | 13.4 | 0.177 |
| bit-perfect, effort 8 | 6.12 | 20.76 | 2.62 | 20.0 | 0.118 |
| bit-perfect, effort 5 | 6.12 | 20.77 | 0.552 | 4.45 | 0.530 |
| bit-perfect, effort 6 | 6.12 | 20.77 | 0.566 | 4.46 | 0.529 |
| bit-perfect, effort 3 | 6.12 | 20.77 | 0.473 | 3.88 | 0.609 |
| bit-perfect, effort 4 | 6.12 | 20.77 | 0.477 | 3.93 | 0.600 |
| OpenJPEG 2.5, best of 8 settings | 6.13 | 20.79 | – | 4.55 | 0.518 |
| OpenJPEG 2.5, bypass | 6.40 | 21.70 | – | 0.345 | 6.84 |
| bit-perfect, effort 0 | 6.49 | 22.02 | 0.079 | 0.640 | 3.68 |
| bit-perfect, effort 1 | 6.49 | 22.02 | 0.135 | 1.11 | 2.12 |
| bit-perfect, effort 2 | 6.49 | 22.02 | 0.285 | 2.25 | 1.05 |
| OpenJPEG 2.5, defaults | 6.49 | 22.02 | – | 0.620 | 3.81 |
| bit-perfect PNG, effort 9 | 7.23 | 24.53 | 1.12 | 5.96 | 0.396 |
| bit-perfect PNG, effort 5 | 7.24 | 24.55 | 0.258 | 1.15 | 2.05 |

<!-- end -->

### 12 bits per sample

The format has this depth, but our encoder stores only 8 and 16 bits, so these samples are
stored with 16. The images are those with 16 bits, without the lowest four. How the 12 bits
are placed among the 16 changes the size. Scaled to the whole range, with the highest bits repeated in
the lowest:

<!-- table JPEG 2000 kind 12bit -->
4 images, 2.36 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 9 | 5.51 | 18.68 | 5.29 | 32.9 | 0.072 |
| bit-perfect, effort 7 | 5.52 | 18.73 | 1.64 | 13.1 | 0.180 |
| bit-perfect, effort 8 | 5.52 | 18.73 | 3.19 | 19.7 | 0.120 |
| bit-perfect, effort 6 | 5.54 | 18.79 | 0.554 | 4.37 | 0.540 |
| bit-perfect, effort 5 | 5.54 | 18.79 | 0.550 | 4.41 | 0.535 |
| bit-perfect, effort 4 | 5.54 | 18.79 | 0.476 | 3.83 | 0.616 |
| bit-perfect, effort 3 | 5.54 | 18.79 | 0.470 | 3.84 | 0.615 |
| bit-perfect PNG, effort 9 | 5.57 | 18.88 | 1.45 | 9.58 | 0.246 |
| OpenJPEG 2.5, best of 8 settings | 5.58 | 18.92 | – | 4.43 | 0.532 |
| bit-perfect PNG, effort 5 | 5.59 | 18.96 | 0.254 | 1.22 | 1.93 |
| bit-perfect, effort 2 | 6.03 | 20.43 | 0.279 | 2.21 | 1.07 |
| bit-perfect, effort 1 | 6.03 | 20.45 | 0.136 | 1.09 | 2.16 |
| bit-perfect, effort 0 | 6.37 | 21.60 | 0.080 | 0.638 | 3.70 |
| OpenJPEG 2.5, defaults | 6.37 | 21.60 | – | 0.609 | 3.87 |
| OpenJPEG 2.5, bypass | 6.40 | 21.70 | – | 0.345 | 6.84 |

<!-- end -->

As numbers from 0 to 4095:

<!-- table JPEG 2000 kind 12bitlow -->
4 images, 2.36 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect, effort 7 | 3.81 | 12.91 | 1.35 | 10.7 | 0.220 |
| bit-perfect, effort 8 | 3.81 | 12.91 | 2.65 | 16.2 | 0.146 |
| bit-perfect, effort 9 | 3.81 | 12.91 | 4.40 | 27.1 | 0.087 |
| bit-perfect, effort 4 | 3.81 | 12.92 | 0.390 | 3.13 | 0.753 |
| bit-perfect, effort 3 | 3.81 | 12.92 | 0.390 | 3.14 | 0.750 |
| bit-perfect, effort 6 | 3.81 | 12.92 | 0.461 | 3.58 | 0.658 |
| bit-perfect, effort 5 | 3.81 | 12.92 | 0.458 | 3.63 | 0.651 |
| OpenJPEG 2.5, best of 8 settings | 3.81 | 12.92 | – | 3.39 | 0.695 |
| OpenJPEG 2.5, bypass | 4.02 | 13.62 | – | 0.284 | 8.31 |
| bit-perfect, effort 0 | 4.03 | 13.66 | 0.064 | 0.497 | 4.75 |
| bit-perfect, effort 1 | 4.03 | 13.66 | 0.114 | 0.881 | 2.68 |
| bit-perfect, effort 2 | 4.03 | 13.66 | 0.229 | 1.78 | 1.32 |
| OpenJPEG 2.5, defaults | 4.03 | 13.67 | – | 0.453 | 5.21 |
| bit-perfect PNG, effort 9 | 5.23 | 17.73 | 1.31 | 7.61 | 0.310 |
| bit-perfect PNG, effort 5 | 5.25 | 17.79 | 0.253 | 1.19 | 1.98 |

<!-- end -->
