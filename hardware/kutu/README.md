# PDB + Pico kutusu

Matek Mini Power Hub V3.1 (PDB) ile Pico 2 için 3D baskı kutu. PDB altta, Pico onun üstünde durur.
Çevre birimleri duvarlardaki 2,54 mm dişi soketlerden takılır. Kapak tek M2 vidayla kapanır.

![Önizleme](onizleme.png)

## Parçalar

| Dosya | Adet | Not |
|---|---|---|
| `kutu-govde.stl` | 1 | Tabanı aşağıda bas |
| `kutu-kapak.stl` | 1 | Baskı konumunda (levha aşağıda) |
| `kutu-tapa-1x3.stl` | gerektiği kadar | Boş 1×3 yuvayı kapatır; soket gibi içeriden itilir |
| `kutu-tapa-1x4.stl` | gerektiği kadar | Boş 1×4 yuvayı kapatır |

Dış ölçü yaklaşık 68,5 × 50 × 30 mm (kulaklar dahil en 66 mm).

**Baskı:** 0,4 mm nozul, 3 çevre (1,2 mm et), destek gerekmez. Etiketler duvara 0,4 mm kazınmıştır.

**Gereken vidalar:**
- 4 × M3 × 5 (PDB direklerine; 6 mm olursa tabandan çıkar),
- 4 × M2 × 6–8 (Pico direklerine; doğrudan plastiğe),
- 1 × M2 × 6 (kapak).

USB penceresinin altında pilin XT60 fişi için 19 × 11 mm pencere var (XT60 gövdesi yaklaşık 15,8 × 8,2 mm).
USB'nin tam karşısındaki duvarda üstten 16 mm derin, 12 mm geniş bir çentik var (kablo çıkışı); kapağın dudağı da orada açık.

Araca bağlamak için iki kulakta M3 delik var.

## Soket yuvaları

| Duvar | Yuvalar |
|---|---|
| Uzun duvar 1 | FL, FR, RL, RR (LED zincirleri), SBUS (O4) — 1×3 |
| Uzun duvar 2 | STR (direksiyon), ESC, G1, G2 (gimbal), FAN — 1×3 |
| USB'nin karşısındaki kısa duvar | GPS, SD — 1×4 (sonraki adımlar için), ortada üstten çentik |
| USB duvarı | Pico'nun USB penceresi, altında XT60 penceresi |

1×3 yuvaların boyu 9,8 mm (`wl3`); 1×4 yuvaların boyu 12,56 mm (`wl4`; 2,54 mm adım + 2 mm).

Soketi içeriden pencereye it. Dış yüzdeki ince set soketin dışarı kaçmasını önler, ama fiş
takarken soketi içeri iter: her soketi çerçevesine bir damla yapıştırıcıyla sabitle. Kapakta, Pico'nun BOOTSEL düğmesinin üstünde tel ile basmak için küçük bir delik ve
durum LED'i için ışık deliği var.

## Montaj sırası

1. PDB'yi alt direklere vidala. Pilin kablosunu XT60 penceresinden geçir; pencerenin hemen arkasında
   Pico'nun direkleri var, kablo ikisinin arasından (yaklaşık 7 mm) PDB'ye gider.
2. PDB'ye gidecek bütün kabloları (Pico'nun 5 V beslemesi, ESC, O4, fan, LED beslemeleri) şimdi
   lehimle; Pico takılınca PDB'nin pedlerine erişilmez.
3. Pico'yu üst direklere vidala; USB ağzı pencereye bakar.
4. Soketleri yuvalara it, yapıştır, kablolarını Pico'ya lehimle.
5. Kapağın iki dilini uzak duvardaki yarıklara geçir, USB tarafını indir, M2 vidayı tak.

## Ölçüleri değiştirmek

Bütün ölçüler [`kutu.pipe`](kutu.pipe) dosyasının başında. `DOGRULA` yazanlar internetten ve genel
bilgiden alınmış değerler. Basmadan önce şunları kumpasla ölç:
- soket gövdesi,
- Pico'nun USB taşması, BOOTSEL ve LED konumu,
- kablo fişinin kalıbı,
- PDB delik çapı.

Pico'nun altında ve üstünde lehimli parçalar için pay (`pdb_ust`, `pico_ust`) değişkenlerde. Bunlar
değişince USB penceresi, soket sırası ve kapak birlikte kayar. `pico_ust` en az 8 olmalı; daha azında
kapağın dudağı soket çerçevelerine çarpar.

Değiştirdikten sonra STL'leri Sculta (`sculta` komutu) ile yeniden üret, örneğin gövde için:

```bash
cp kutu.pipe /tmp/k.pipe && echo 'govde = govde | move(0,0,0)' >> /tmp/k.pipe && sculta eval -u mm -o kutu-govde.stl /tmp/k.pipe
```

`kapak_baski`, `tapa` ve `tapa4` parçaları için de aynı şekilde.
