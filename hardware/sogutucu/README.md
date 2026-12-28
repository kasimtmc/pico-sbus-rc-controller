# O4 fan soğutucusu (SG90 motoru)

DJI O4 (Lite) hava ünitesinin üstüne, onu çerçeveye bağlayan M2 vidalarla oturan küçük bir fan.
Motor, bir SG90 servodan sökülen DC motordur. Pervane havayı aşağı, O4'ün üstüne üfler; hava
dört yandaki 8 mm boşluktan çıkar. Motor SG90'ın kendi kartıyla kalır; kartın sinyali GP0'a bağlanır ve uygulamada Fan → Sürüş biçimi → Servo sinyali seçilir.

Servonun nasıl fana çevrildiği aşağıda, [Servodan fan yapmak](#servodan-fan-yapmak) bölümünde.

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

## Servodan fan yapmak

SG90'ın kendi kartı motoru sürmeye devam eder, böylece hız ayarı için MOSFET gerekmez. Kart, gelen
darbeyi potansiyometrenin (geri bildirim, "encoder") okuduğu konumla karşılaştırıp motoru sürer. Dişliler
sökülünce pot artık dönmez ve kart hep aynı konumu okur; pot doğru konumdaysa motor darbeye göre hızlanıp
yavaşlayan sürekli dönen bir motor gibi çalışır.

1. **Servoyu aç.** Alt kapağın dört vidasını sök, üst kapağı kaldır.
2. **Bütün dişlileri sök.** Çıkış dişlisi dahil hepsini çıkar. Yalnızca motorun milinin ucundaki küçük pirinç dişli kalır; pervane ona geçer.
3. **Motoru plastik kaptan çıkar, kartı koparma.** Motoru SG90'ın plastik gövdesinden tamamen çıkar; iki ucu kartın motor pedlerine lehimli kalmalı. Kablo kısaysa uçları uzat.
4. **Potu konumla.** Potun ortasında, çıkış milinin ucunun girdiği dikdörtgen bir yuva var. Bu yuvayı (pot milini) elle çevirip **motorla 90 derece** açı yapacak konuma getir ve orada bırak; dişliler olmadığı için artık dönmez. Yukarıdan bakınca yuva ile motor şöyle durmalı:

   ```
   ▭  □
   │  └─ motor
   └──── pot yuvası (kısa kenarı motora doğru)
   ```

   Kartı ve potu küçük bir kılıfa ya da makaron içine koy, motorun yanına bağla.
5. **Kabloları bağla.** Kahverengi GND'ye, kırmızı +5V rayına, turuncu sinyal Pico'nun **GP0**'ına (1. bacak).
6. **Uygulamada aç.** Ayarlar → Fan kartında Sürüş biçimini **Servo sinyali** yap, hızı %1–100 arasında seç ve kaydet. %0'da kart darbe almaz, motor durur.

Firmware'in varsayılanı bu servoya göre: hız yalnızca Arduino'daki `write(85)` (en yavaş) ile
`write(100)` (en hızlı) arasında, yani 1472–1555 µs'de değişiyor. Uygulamada %1 ≈ 1471 µs,
%100 = 1555 µs; bunlar Fan kartındaki **Başlangıç darbesi** (1471) ve **Hız aralığı** (84) alanları.

**Sorun giderme:**

- **Motor her değerde aynı hızda dönüyor:** Pot doğru konumda değil. Dikdörtgen yuvanın motorla 90 derece yaptığını kontrol et. Olmazsa potu çevirip yuvanın öbür ucunu motora yakın konuma getir ve yeniden dene.
- **Hız bandı farklı bir yerde:** Başka bir SG90'da bant kayabilir. Arduino'da `write()` değerlerini tek tek deneyip en yavaş ve en hızlı değeri bul (arduino-pico'da `write(a)` = 1000 + a × 1000 / 180 µs). Başlangıç darbesine en yavaşı, hız aralığına iki değerin farkını yaz.
- **Fan ters yöne üflüyor:** Motorun iki ucunu kartın pedlerinde yer değiştir. (Fan kartındaki "Ters yön" darbeyi bandın dışına iter, bu servoda işe yaramaz.)

Arduino'da bandı bulmak için kısa bir deneme kodu (sinyal GP0'da):

```cpp
#include <Servo.h>
Servo s;
void setup() { s.attach(0); Serial.begin(115200); }
void loop() {
  for (int a = 80; a <= 105; a++) { s.write(a); Serial.println(a); delay(1500); }
}
```

## Montaj

1. Motoru yukarıdaki gibi SG90'dan çıkar; mildeki pirinç dişli yerinde kalsın.
2. Motoru yuvaya mili aşağı bakacak şekilde it (yuva motorun yassı şekline göre), dudağına otursun; kenarından yapıştır. Kablo uçları yuvanın üstünde açıkta kalır.
3. Pervaneyi alttan dişliye bas: göbeğin boynu yuva tabanındaki delikten geçer, delik dişliden 0,1 mm dar. Gerekirse bir damla yapıştırıcı; motorun yüzüne bulaştırma.
4. Fanı çalıştır, havanın aşağı üflediğini elinle kontrol et. Yukarı üflüyorsa motorun iki ucunu kartın pedlerinde yer değiştir.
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
