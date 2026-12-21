# Performance of the QOI encoder

Compared with `qoi.h`, the reference implementation, with the `qoi` crate, and with our
other encoders at their fastest. QOI leaves no choice to the encoder, so effort and preset
change nothing, and every encoder should give the same size. The images that need 16 bits are
left out, because QOI cannot store them.

## How it was measured

- An AMD Ryzen AI 7 350, with 8 cores and 16 threads, running Linux.
- From memory to memory: the time goes from the pixels to the whole file, both in memory.
  Reading the images is not part of it, nor is giving the pixels the form that another
  library takes. For `qoi.h` it includes the copy of the file out of its own memory.
  Encoding is so fast that each image is encoded five times, and the shortest time counts.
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

<!-- table QOI all -->
67 images, 80.7 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 54.7 | 5.43 | 1.99 | 3.14 | 25.7 |
| bit-perfect PNG, effort 0 | 67.5 | 6.69 | 0.606 | 2.82 | 28.6 |
| qoi 0.4.1 | 81.1 | 8.04 | – | 0.242 | 333.9 |
| bit-perfect | 81.1 | 8.04 | 0.053 | 0.267 | 302.2 |
| qoi.h | 81.1 | 8.04 | – | 0.314 | 256.7 |

<!-- end -->

## By kind of image

### Graphics

Screenshots, diagrams, icons and cut-outs.

<!-- table QOI kind graphics -->
21 images, 28.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 5.38 | 1.52 | 0.503 | 0.895 | 31.7 |
| bit-perfect PNG, effort 0 | 7.71 | 2.17 | 0.134 | 0.507 | 56.0 |
| qoi 0.4.1 | 9.50 | 2.68 | – | 0.039 | 719.5 |
| bit-perfect | 9.50 | 2.68 | 0.010 | 0.048 | 591.1 |
| qoi.h | 9.50 | 2.68 | – | 0.050 | 568.1 |

<!-- end -->

### Paintings

Digital paintings, the images that the preset `Picture` is for.

<!-- table QOI kind painting -->
11 images, 26.3 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 22.2 | 6.75 | 0.754 | 1.18 | 22.2 |
| bit-perfect PNG, effort 0 | 25.8 | 7.85 | 0.228 | 1.24 | 21.1 |
| qoi 0.4.1 | 30.9 | 9.42 | – | 0.107 | 244.6 |
| bit-perfect | 30.9 | 9.42 | 0.018 | 0.115 | 228.9 |
| qoi.h | 30.9 | 9.42 | – | 0.135 | 195.3 |

<!-- end -->

### Photographs

With 8 bits per sample.

<!-- table QOI kind photo -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 18.2 | 11.19 | 0.422 | 0.589 | 22.1 |
| bit-perfect PNG, effort 0 | 22.7 | 13.96 | 0.140 | 0.656 | 19.8 |
| qoi 0.4.1 | 25.7 | 15.83 | – | 0.056 | 232.0 |
| bit-perfect | 25.7 | 15.83 | 0.013 | 0.062 | 211.1 |
| qoi.h | 25.7 | 15.83 | – | 0.080 | 161.5 |

<!-- end -->

### Scans

Old books, engravings and maps.

<!-- table QOI kind scan -->
8 images, 7.85 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 5.39 | 5.50 | 0.192 | 0.295 | 26.6 |
| bit-perfect PNG, effort 0 | 7.00 | 7.14 | 0.051 | 0.207 | 38.0 |
| qoi 0.4.1 | 9.79 | 9.98 | – | 0.026 | 306.6 |
| bit-perfect | 9.79 | 9.98 | 0.006 | 0.028 | 279.7 |
| qoi.h | 9.79 | 9.98 | – | 0.031 | 255.3 |

<!-- end -->

### Textures

From video games.

<!-- table QOI kind texture -->
12 images, 5.15 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 3.65 | 5.66 | 0.124 | 0.181 | 28.5 |
| bit-perfect PNG, effort 0 | 4.33 | 6.72 | 0.053 | 0.206 | 25.0 |
| qoi 0.4.1 | 5.13 | 7.97 | – | 0.013 | 392.9 |
| bit-perfect | 5.13 | 7.97 | 0.005 | 0.015 | 354.3 |
| qoi.h | 5.13 | 7.97 | – | 0.019 | 278.4 |

<!-- end -->

## By property

An image can have several of these properties, and be in several tables.

### Transparency

Real images with pixels that are not opaque.

<!-- table QOI alpha -->
16 images, 11.4 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 6.17 | 4.33 | 0.255 | 0.416 | 27.4 |
| bit-perfect PNG, effort 0 | 7.37 | 5.18 | 0.091 | 0.386 | 29.5 |
| qoi 0.4.1 | 9.87 | 6.93 | – | 0.025 | 454.7 |
| bit-perfect | 9.87 | 6.93 | 0.007 | 0.029 | 391.1 |
| qoi.h | 9.87 | 6.93 | – | 0.032 | 352.3 |

<!-- end -->

### Gray

Few real images are gray:

<!-- table QOI gray -->
3 images, 2.89 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 1.89 | 5.23 | 0.074 | 0.111 | 26.0 |
| bit-perfect PNG, effort 0 | 1.94 | 5.37 | 0.016 | 0.060 | 47.9 |
| qoi 0.4.1 | 4.22 | 11.67 | – | 0.010 | 300.2 |
| bit-perfect | 4.22 | 11.67 | 0.002 | 0.011 | 269.3 |
| qoi.h | 4.22 | 11.67 | – | 0.011 | 269.0 |

<!-- end -->

So here are also the photographs with 8 bits made gray:

<!-- table QOI kind gray -->
15 images, 13.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect PNG, effort 0 | 7.90 | 4.87 | 0.078 | 0.289 | 44.9 |
| bit-perfect WebP, effort 0 | 11.0 | 6.76 | 0.345 | 0.539 | 24.1 |
| qoi 0.4.1 | 16.6 | 10.20 | – | 0.057 | 226.6 |
| bit-perfect | 16.6 | 10.20 | 0.012 | 0.059 | 219.9 |
| qoi.h | 16.6 | 10.20 | – | 0.060 | 217.4 |

<!-- end -->

### At most 256 colors

The real ones are few and small, or gray:

<!-- table QOI few-colors -->
5 images, 1.94 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect PNG, effort 0 | 0.878 | 3.62 | 0.011 | 0.028 | 70.6 |
| bit-perfect WebP, effort 0 | 0.881 | 3.63 | 0.042 | 0.059 | 33.0 |
| qoi 0.4.1 | 1.80 | 7.41 | – | 0.006 | 300.6 |
| bit-perfect | 1.80 | 7.41 | 0.002 | 0.007 | 292.5 |
| qoi.h | 1.80 | 7.41 | – | 0.007 | 270.1 |

<!-- end -->

The opaque graphics reduced to 256 colors, without dithering:

<!-- table QOI kind palette -->
9 images, 22.0 megapixels:

| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |
|---|---|---|---|---|---|
| bit-perfect WebP, effort 0 | 1.19 | 0.43 | 0.281 | 0.437 | 50.4 |
| bit-perfect PNG, effort 0 | 1.43 | 0.52 | 0.034 | 0.127 | 173.6 |
| qoi 0.4.1 | 3.49 | 1.27 | – | 0.024 | 922.8 |
| qoi.h | 3.49 | 1.27 | – | 0.028 | 785.3 |
| bit-perfect | 3.49 | 1.27 | 0.007 | 0.039 | 560.8 |

<!-- end -->
