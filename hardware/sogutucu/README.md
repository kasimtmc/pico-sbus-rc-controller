# O4 fan soğutucusu (SG90 motoru)

DJI O4 (Lite) hava ünitesinin üstüne, onu çerçeveye bağlayan M2 vidalarla oturan küçük bir fan.
Motor, bir SG90 servodan sökülen DC motordur. Pervane havayı aşağı, O4'ün üstüne üfler; hava
dört yandaki 8 mm boşluktan çıkar. Fan Pico'nun FAN çıkışından (GP10, MOSFET üzerinden) sürülür.

![Önizleme](onizleme.png)

## Parçalar

| Dosya | Adet | Not |
|---|---|---|
| `sogutucu-govde.stl` | 1 | Tabanı aşağıda bas. Kollar ve motor yuvasının tabanı köprüyle basılır, destek gerekmez |
| `sogutucu-pervane.stl` | 1 | Göbek aşağıda bas; 0,2 mm katman önerilir. Reçine yazıcı daha iyi sonuç verir |
| `sogutucu-ara.stl` | 4 | O4 ile taban arası 8 mm ara; yerine M2 naylon ara da olur |
| `sogutucu-alt.stl` | 1 | O4'ün altına giden düz plaka, 4 mm araları kendinden. Plaka aşağıda bas, destek gerekmez |

Yükseklik O4'ün üstünden motor yuvasının ağzına kadar yaklaşık 24 mm, motorun tepesine kadar yaklaşık 31 mm.
Vida: O4'ü bağlayan M2 vidaların yaklaşık 10–12 mm daha uzunları (ara 8 + taban 1,6 + pay).
Alt plakayla birlikte bütün yığın (alt plaka 1,6 + ara 4 + O4 kartı + ara 8 + taban 1,6) yaklaşık 17 mm;
bunun için M2 × 20 vida ve somun yeter.

## Montaj

1. Motoru SG90'dan sök; mildeki pirinç dişli yerinde kalsın.
2. Motoru yuvaya mili aşağı bakacak şekilde it (yuva motorun yassı şekline göre), dudağına otursun; kenarından yapıştır. Kablo uçları yuvanın üstünde açıkta kalır.
3. Pervaneyi alttan dişliye bas: göbeğin boynu yuva tabanındaki delikten geçer, delik dişliden 0,1 mm dar. Gerekirse bir damla yapıştırıcı; motorun yüzüne bulaştırma.
4. Fanı çalıştır, havanın aşağı üflediğini elinle kontrol et. Yukarı üflüyorsa motorun iki kablosunu ters bağla.
5. Araları O4'ün deliklerine koy, gövdeyi üstüne yerleştir, uzun vidalarla çerçeveye vidala.

## Ölçüleri değiştirmek

Bütün ölçüler [`sogutucu.pipe`](sogutucu.pipe) dosyasının başında:

- **O4:** DJI'ın çiziminden: 30 × 30 mm, delik aralığı 25,5 mm (delik Ø2,6), üst parçalarla 6 mm.
- **Motor:** kumpasla ölçüldü: 10 × 8 mm yassı gövde, 13,5 mm boy, mil 3 mm çıkıyor, ucundaki dişli Ø2,2 × 2 mm.

STL'leri Sculta ile yeniden üret, örneğin gövde için:

```bash
cp sogutucu.pipe /tmp/s.pipe && echo 'x = govde_baski | move(0,0,0)' >> /tmp/s.pipe && sculta eval -u mm -o sogutucu-govde.stl /tmp/s.pipe
```

`pervane`, `ara` ve `alt_govde` parçaları için de aynı şekilde.
