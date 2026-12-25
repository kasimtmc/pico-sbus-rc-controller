# PDB + Pico kutusu

Matek Mini Power Hub V3.1 (PDB) ile Pico 2 için 3D baskı kutu. PDB altta, Pico onun üstünde durur.
Çevre birimleri duvarlardaki 2,54 mm dişi soketlerden takılır. Kapak tek M2 vidayla kapanır.

![Önizleme](onizleme.png)

## Parçalar

| Dosya | Adet | Not |
|---|---|---|
| `kutu-govde.stl` | 1 | Tabanı aşağıda bas |
| `kutu-kapak.stl` | 1 | Baskı konumunda (levha aşağıda) |
| `kutu-tapa-1x3.stl` | gerektiği kadar | Boş 1×3 yuvayı kapatır |
| `kutu-tapa-1x4.stl` | gerektiği kadar | Boş 1×4 yuvayı kapatır |

Dış ölçü yaklaşık 68,5 × 50 × 28 mm (kulaklar dahil en 66 mm).

**Baskı:** 0,4 mm nozul, 3 çevre (1,2 mm et), destek gerekmez. Etiketler duvara 0,4 mm kazınmıştır.

**Gereken vidalar:**
- 4 × M3 (PDB direklerine),
- 4 × M2 (Pico direklerine; doğrudan plastiğe),
- 1 × M2 × 6 (kapak).

Araca bağlamak için iki kulakta M3 delik var.

## Soket yuvaları

| Duvar | Yuvalar |
|---|---|
| Uzun duvar 1 | FL, FR, RL, RR (LED zincirleri), SBUS (O4) — 1×3 |
| Uzun duvar 2 | STR (direksiyon), ESC, G1, G2 (gimbal), FAN — 1×3 |
| USB'nin karşısındaki kısa duvar | GPS, SD — 1×4 (sonraki adımlar için) |
| USB duvarı | Pico'nun USB penceresi, iki yanında güç kablosu delikleri |

Soketi içeriden pencereye it, ağzı duvarla aynı hizada dursun. Gevşekse bir damla
yapıştırıcı yeter. Kapakta, Pico'nun BOOTSEL düğmesinin üstünde tel ile basmak için küçük bir delik ve
durum LED'i için ışık deliği var.

## Montaj sırası

1. PDB'yi alt direklere vidala, güç kablolarını USB duvarındaki deliklerden geçir.
2. Pico'yu üst direklere vidala; USB ağzı pencereye bakar.
3. Soketleri yuvalara it, kablolarını Pico'ya ve PDB'ye lehimle.
4. Kapağın iki dilini uzak duvardaki yarıklara geçir, USB tarafını indir, M2 vidayı tak.

## Ölçüleri değiştirmek

Bütün ölçüler [`kutu.pipe`](kutu.pipe) dosyasının başında. `DOGRULA` yazanlar internetten ve genel
bilgiden alınmış değerler. Basmadan önce şunları kumpasla ölç:
- soket gövdesi,
- Pico'nun USB taşması, BOOTSEL ve LED konumu,
- kablo fişinin kalıbı,
- PDB delik çapı.

Pico'nun altında ve üstünde lehimli parçalar için pay (`pdb_ust`, `pico_ust`) değişkenlerde. Bunlar
değişince USB penceresi, soket sırası ve kapak birlikte kayar.

Değiştirdikten sonra STL'leri Sculta (`sculta` komutu) ile yeniden üret, örneğin gövde için:

```bash
cp kutu.pipe /tmp/k.pipe && echo 'govde = govde | move(0,0,0)' >> /tmp/k.pipe && sculta eval -u mm -o kutu-govde.stl /tmp/k.pipe
```

`kapak_baski`, `tapa` ve `tapa4` parçaları için de aynı şekilde.
