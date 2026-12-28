# O4 kamera tutucusu

DJI O4 kamera modülünü yan deliklerinden tutan U beşik. Altında dişli, iki ucu açık 16 mm bir tüp var;
kamera kablosu içinden geçer. Tüp kaportadaki ya da plakadaki 16 mm'lik bir delikten geçer ve alttan somunla sıkılır.

![Önizleme](onizleme.png)

## Parçalar

| Dosya | Adet | Not |
|---|---|---|
| `kamera-tutucu.stl` | 1 | Tüpün ucu yatakta bas (dişler dik çıkar), destek gerekmez |
| `kamera-somun.stl` | 1 | Düz bas; altıgen, anahtar ağzı 21 mm |

- **Tüp:** Dişin tepesinde 16 mm, boyu 16 mm. İç boşluk 10 mm ve beşiğin tabanını da deler. Diş adımı 2 mm, derinliği 1 mm. Girişte pah var.
- **Kablo yolu:** Tüp kameranın biraz arkasına kaydırıldı; delik kameranın arka yüzünden 3 mm taşar. Arka konnektörden çıkan kablo kameranın arkasından doğrudan tüpe iner.
- **Somun:** Somunun dişi tüpünkünden yarıçapta 0,3 mm geniş.
- **Delik:** Tüpün geçeceği deliği 16,5 mm aç. Sıkılabilecek en kalın plaka yaklaşık 10 mm.
- **Vida:** 4 × M2 × 5. Beşiğin yan plakası 2 mm; DJI vidanın kameraya en çok 3,1 mm girmesine izin veriyor, M2 × 5 buna tam uyuyor.

## Montaj

1. Kablonun ucunu tüpün altından geçirip kameraya tak. Sonra kamerayı beşiğe lens öne bakacak şekilde yerleştir; ön yüzü yan plakaların ön kenarıyla hizalı olmalı.
2. Yan plakalardaki dört delikten M2 × 5 vidaları kameraya tak. Daha uzun vida kameranın içine dayanır.
3. Tüpü delikten geçir, somunu alttan çevirerek sık.

## Ölçüleri değiştirmek

Bütün ölçüler [`kamera-tutucu.pipe`](kamera-tutucu.pipe) dosyasının başında. Kamera ölçüleri DJI'ın çiziminden.
Diş çok sıkı ya da çok gevşek gelirse `somun_bosluk`'u değiştir (0,3), sonra STL'leri yeniden üret:

```bash
cp kamera-tutucu.pipe /tmp/k.pipe && echo 'x = tutucu_baski | move(0,0,0)' >> /tmp/k.pipe && sculta eval -u mm -o kamera-tutucu.stl /tmp/k.pipe
```

Somun için `somun` parçasıyla aynı şekilde.
