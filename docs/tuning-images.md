# Real images used for tuning

The choices that each effort and preset of the encoders make were measured on
these images, besides the generated ones of `bit-perfect-conformance`. They are
not in the repository: no test depends on them, and not all of them may be
redistributed. To repeat the measurements, download them to `test-imgs/`, which
Git ignores, with these names: the part before the first `-` is the kind that
`compare_png` and the other examples add up. WebP and QOI cannot store the 16-bit
photographs, so `compare_webp` and `compare_qoi` leave them out.

| Kind | Images | Megapixels |
|---|---|---|
| graphics | 21 | 28.4 |
| painting | 11 | 26.3 |
| photo | 15 | 13.0 |
| photo16 | 4 | 2.4 |
| scan | 8 | 7.8 |
| texture | 12 | 5.2 |

Few of them have at most 256 colors, so the choices about palettes are the least
tested.

## Licenses

As stated by the sources when the images were downloaded, in December 2026:

1. The terms of the site of the 16-bit photographs, imagecompression.info, have
   not been checked: do not redistribute these images before reading them.
2. The images come from the archive of the QOI benchmark, which collects them
   from several sources with licenses of their own.
3. The Kodak images are described by the site as released for unrestricted use.

## List

The hash is the start of the SHA-256 of the file. The 16-bit photographs are
crops, converted to PNG: the source gives the position.

| File | Size | License | SHA-256 | Source |
|---|---|---|---|---|
| graphics-commons_A_Course_of_Shingles_diagram | 488×477 | Public domain | `4af191440ff5240e` | [link](<https://commons.wikimedia.org/wiki/File:A_Course_of_Shingles_diagram.png>) |
| graphics-commons_Blood_clot_diagram_pt | 468×245 | CC BY-SA 3.0 | `2149709a706bfae5` | [link](<https://commons.wikimedia.org/wiki/File:Blood_clot_diagram_pt.png>) |
| graphics-commons_Krita_5.0.0_screenshot | 1553×949 | CC BY-SA 4.0 | `e4c21a924f734c79` | [link](<https://commons.wikimedia.org/wiki/File:Krita_5.0.0_screenshot.png>) |
| graphics-commons_Krita_screenshot | 1920×1007 | GPLv3 | `6715ceb6b9101c02` | [link](<https://commons.wikimedia.org/wiki/File:Krita_screenshot.png>) |
| graphics-commons_Littleboy_inner1_info | 627×1007 | Public domain | `a0e8cc7053fac9f6` | [link](<https://commons.wikimedia.org/wiki/File:Littleboy_inner1_info.png>) |
| graphics-commons_Population_Pie_Chart_for_1939 | 800×615 | CC BY-SA 4.0 | `ba3eddca2a8887d8` | [link](<https://commons.wikimedia.org/wiki/File:Population_Pie_Chart_for_1939.png>) |
| graphics-game_Hanlons_Razor__Hanlon_27s_Razor__HRAZOR_Menu_Screen | 1200×960 | mixed (2) | `cbbb5c8a492fdfc6` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-icon_512_actions-mail-reply-all | 512×512 | mixed (2) | `fbab79334420481e` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-icon_512_apps-preferences-desktop-keyboard-shortcuts | 512×512 | mixed (2) | `a6e42df6e91619b2` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-icon_512_status-weather-few-clouds-night | 512×512 | mixed (2) | `8de5a19cf821ed6c` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-icon_64_actions-go-next | 64×64 | mixed (2) | `4340ad9a92d9c6ca` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-icon_64_actions-media-record | 64×64 | mixed (2) | `125cf2e7ebb80cae` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-icon_64_devices-printer | 64×64 | mixed (2) | `14a0f7a486ae4706` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-pngimg_scanner_PNG11354 | 1280×960 | mixed (2) | `dea1d1e022bb3398` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-pngimg_skeleton_PNG42629 | 280×495 | mixed (2) | `eff775482027aef8` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-pngimg_superman_PNG60 | 533×380 | mixed (2) | `8a2e90fe33f455cd` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-screenshot_game_CRITICAL_HIT_ | 440×480 | mixed (2) | `e6a3317fa4c05b17` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-screenshot_game_TowerFall_Mirage | 960×720 | mixed (2) | `e6c44e7ab8473902` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-screenshot_web_news.ycombinator.com | 1325×1450 | mixed (2) | `5f201bff1c89c650` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-screenshot_web_nytimes.com | 1313×5780 | mixed (2) | `7f7fc6255245adef` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| graphics-screenshot_web_sublime | 1008×9513 | mixed (2) | `78dfe944a4668a49` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| painting-Dark_Forest | 2100×1334 | CC BY-SA 4.0 | `75ef204bc02a5ae5` | [link](<https://commons.wikimedia.org/wiki/File:Dark_Forest.png>) |
| painting-Digital_Painting_Gbaz_Th_r_se | 1500×1500 | CC0 | `28a26d8a3a503a97` | [link](<https://commons.wikimedia.org/wiki/File:Digital_Painting_Gbaz%C3%A9_Th%C3%A9r%C3%A8se.png>) |
| painting-Digital_painting_CAFE | 1414×2000 | CC0 | `bfba6d2bc564e9ba` | [link](<https://commons.wikimedia.org/wiki/File:Digital_painting_CAFE.png>) |
| painting-Gfx_Pepper-and-Carrot_by-David-Revoy_E02P01-2 | 1427×1191 | CC BY 4.0 | `6b2b8fa7e08a545f` | [link](<https://commons.wikimedia.org/wiki/File:Gfx_Pepper-and-Carrot_by-David-Revoy_E02P01-2.png>) |
| painting-John_O_Donohue_Postcard_2023 | 2100×1500 | CC0 | `1a1851512ddf5718` | [link](<https://commons.wikimedia.org/wiki/File:John_O%27Donohue_Postcard_2023.png>) |
| painting-Pepper_Carrot_Lord_Azeirf | 470×832 | CC BY 4.0 | `a471253cc1909dde` | [link](<https://commons.wikimedia.org/wiki/File:Pepper%26Carrot_Lord_Azeirf.png>) |
| painting-Pepper_Carrot_Queen_Aiel | 536×884 | CC BY-SA 4.0 | `42a392e7cdfc1f60` | [link](<https://commons.wikimedia.org/wiki/File:Pepper%26Carrot_Queen_Aiel.png>) |
| painting-Science_Fantasy_platform_city_on_an_exoplanet | 1024×1024 | Public domain | `1a6da6971de95034` | [link](<https://commons.wikimedia.org/wiki/File:Science_Fantasy_platform_city_on_an_exoplanet.png>) |
| painting-Science_fantasy_cyborg_elf_sending_the_swarm_of_orbs | 1024×1024 | Public domain | `3dd1a5867be644b2` | [link](<https://commons.wikimedia.org/wiki/File:Science_fantasy_%E2%80%93_cyborg_elf_sending_the_swarm_of_orbs.png>) |
| painting-Sunset_-_Landscape_digital_painting_made_in_krita | 3840×2160 | CC BY-SA 4.0 | `66c0a26708b0c30c` | [link](<https://commons.wikimedia.org/wiki/File:Sunset_-_Landscape_digital_painting_made_in_krita.png>) |
| painting-The_assassination_digital_painting_ | 1912×1200 | CC BY-SA 4.0 | `135ba274129a171b` | [link](<https://commons.wikimedia.org/wiki/File:The_assassination_%28digital_painting%29.png>) |
| photo-kodim01 | 768×512 | unrestricted (3) | `a56e27cbf5f843c0` | [link](<https://r0k.us/graphics/kodak/kodak/kodim01.png>) |
| photo-kodim05 | 768×512 | unrestricted (3) | `10349e963c5c813d` | [link](<https://r0k.us/graphics/kodak/kodak/kodim05.png>) |
| photo-kodim08 | 768×512 | unrestricted (3) | `ba23983c76b4832e` | [link](<https://r0k.us/graphics/kodak/kodak/kodim08.png>) |
| photo-kodim13 | 768×512 | unrestricted (3) | `bc34a3ce58dea09d` | [link](<https://r0k.us/graphics/kodak/kodak/kodim13.png>) |
| photo-kodim20 | 768×512 | unrestricted (3) | `3b46c71e3b92a563` | [link](<https://r0k.us/graphics/kodak/kodak/kodim20.png>) |
| photo-kodim23 | 768×512 | unrestricted (3) | `e3111a2fd4da24af` | [link](<https://r0k.us/graphics/kodak/kodak/kodim23.png>) |
| photo-photo_tecnick_RGB_OR_1200x1200_003 | 1200×1200 | mixed (2) | `3ee2562fe57f51bc` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-photo_tecnick_RGB_OR_1200x1200_026 | 1200×1200 | mixed (2) | `ad2f849b2fe64c25` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-photo_tecnick_RGB_OR_1200x1200_090 | 1200×1200 | mixed (2) | `44d895de93e477b9` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-photo_wikipedia_010 | 1724×536 | mixed (2) | `ba24c8bd3559f7c0` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-photo_wikipedia_037 | 1296×864 | mixed (2) | `65f922cf0f857530` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-photo_wikipedia_040 | 1296×864 | mixed (2) | `8347c51cea734488` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-textures_photo_IMGP5505_seamless | 1024×1024 | mixed (2) | `c020885793d49110` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-textures_photo_IMGP5514_seamless_1 | 1024×1024 | mixed (2) | `78eee007672e710c` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo-textures_photo_rock02 | 1024×1024 | mixed (2) | `dd06ee98dd63fd8a` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| photo16-gray16bit_fireworks.pgm | 768×768 | to be checked (1) | `8b6464df31e08c3e` | [link](<https://imagecompression.info/test_images/gray16bit.zip#fireworks.pgm>) (768x768 crop at 789,528) |
| photo16-gray16bit_flower_foveon.pgm | 768×768 | to be checked (1) | `28cb45917658d46d` | [link](<https://imagecompression.info/test_images/gray16bit.zip#flower_foveon.pgm>) (768x768 crop at 500,248) |
| photo16-rgb16bit_fireworks.ppm | 768×768 | to be checked (1) | `3ec6c9d3c79c6f76` | [link](<https://imagecompression.info/test_images/rgb16bit.zip#fireworks.ppm>) (768x768 crop at 789,528) |
| photo16-rgb16bit_flower_foveon.ppm | 768×768 | to be checked (1) | `3afa26be414934a1` | [link](<https://imagecompression.info/test_images/rgb16bit.zip#flower_foveon.ppm>) (768x768 crop at 500,248) |
| scan-Engraving_of_Hon._George_Vail | 697×821 | Public domain | `ae3de34d7967c4c4` | [link](<https://commons.wikimedia.org/wiki/File:Engraving_of_Hon._George_Vail.png>) |
| scan-Love_Is_Here_To_Stay_Sheet_Music_Cover_1 | 548×734 | Public domain | `42b0b0916019862c` | [link](<https://commons.wikimedia.org/wiki/File:Love_Is_Here_To_Stay_Sheet_Music_Cover_1.png>) |
| scan-Map_of_Punjab_wood_engraving_1868 | 927×1362 | Public domain | `72070516afa3809a` | [link](<https://commons.wikimedia.org/wiki/File:Map_of_Punjab,_wood_engraving,_1868.png>) |
| scan-Title_page_engraving_for_Philosophical_Transactions | 1427×770 | Public domain | `341ff58c5baffcb5` | [link](<https://commons.wikimedia.org/wiki/File:Title_page_engraving_for_Philosophical_Transactions.png>) |
| scan-Vercelli_Book_80v_Homily_XV | 692×910 | Public domain | `34ac41c34c408999` | [link](<https://commons.wikimedia.org/wiki/File:Vercelli_Book_80v_Homily_XV.png>) |
| scan-_Arabia_titled_Masle_Hazrat_Rasul_Ke_opens_with_Ik_Onkar | 729×509 | Public domain | `49bcfacd2428b6bb` | [link](<https://commons.wikimedia.org/wiki/File:Sikh_manuscript_on_the_life_of_Muhammad_of_Arabia,_titled_%E2%80%98Masle_Hazrat_Rasul_Ke%E2%80%99,_opens_with_Ik_Onkar.png>) |
| scan-age_of_Lithuanian_Metrica_privilege_book_copy_1597_NIAB_ | 886×1380 | Public domain | `9a43d98a29c8a3fa` | [link](<https://commons.wikimedia.org/wiki/File:Title_page_of_Lithuanian_Metrica_privilege_book_copy_%281597,_NIAB%29.png>) |
| scan-pi._Transc._trad._e_notas_de_M._DE_L.DE_PAULA_MARTINS147 | 1306×1752 | Public domain | `b990058acd06f07c` | [link](<https://commons.wikimedia.org/wiki/File:POESIAS_Manuscrito_do_S%C3%A9c._XVI,_em_port.,_castelhano,_latim_e_tupi._Transc.,_trad._e_notas_de_M._DE_L.DE_PAULA_MARTINS147.png>) |
| texture-textures_pk01_pk01_pan_floor02a_d | 256×256 | mixed (2) | `0f451917d268809f` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk01_pk01_trims01_local | 256×512 | mixed (2) | `cecb21f31303ed40` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk01_pk01_vent_wall03_d | 512×512 | mixed (2) | `146b455abc65052e` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk02_pk02_computer01a_N | 256×512 | mixed (2) | `99d2d13459b6461b` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk02_pk02_wall04a_C | 512×512 | mixed (2) | `ebdf246dc29f6051` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk02_pk02_wall07a_N | 512×512 | mixed (2) | `56951b2e9ab41bbd` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk__maz_leaves1a | 256×256 | mixed (2) | `bd7a3bcfcefb9453` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk_hboxtop | 128×128 | mixed (2) | `115e04e09023cd3a` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_pk_pktilesang1a | 256×256 | mixed (2) | `342fc15745958544` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_plants_plant_17 | 1084×2048 | mixed (2) | `c395b2636840278a` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_plants_plant_32 | 294×992 | mixed (2) | `817f99ca27477a08` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
| texture-textures_plants_plant_51 | 1348×1024 | mixed (2) | `e04ec6b989dec52d` | [link](<https://qoiformat.org/benchmark/qoi_benchmark_suite.tar>) |
