# PDB + Pico kutusu — kısa tasarım

## Amaç

Matek Mini Power Hub V3.1 (PDB) ile Pico 2'yi araç içinde sağlam tutan, 3D yazıcıda basılan bir
kutu. Çevre birimleri kutunun duvarındaki 2,54 mm dişi soketlerden takılıp çıkarılır; kablo sökmeden
LED, servo, O4 değiştirilebilir. Pico'nun USB'si dışarıdan erişilebilir kalır (güncelleme, ayar
uygulaması).

**Hedef dışı:** Su geçirmezlik, O4'ü kutuya almak, soğutma (Pico ve 2S'te boşta duran PDB ısınmaz).

## Kullanıcının kararları

- Et kalınlığı **1,2 mm** (duvar, taban, kapak).
- Çevre birimleri fotoğraftaki gibi **1×N dişi soketlerle** dışarı açılır; en çok çevre birimi kadar
  yuva olur.
- Kapak **tek M2 vidayla** kapanır.
- Pertinaks yok: 74AHCT125, dirençler, MOSFET, kondansatörler **Pico'ya lehimli**.
- Yerleşim **A: üst üste** — PDB altta, Pico üstte.
- **Pico'nun USB soketi için yuva** olacak ve tasarımda buna dikkat edilecek.

## Yaklaşımlar

- **A) Üst üste (seçildi):** En küçük taban (~60×45 mm). PDB pedlerine erişim için Pico sökülür.
- B) Yan yana: Kablolama rahat, ama ~iki kat taban alanı.
- C) Pico dik duvarda: En kısa kablo, ama USB hizası ve lehimli parçalar yüzünden en zor.

## Tasarım (benim kararlarım, düzeltilebilir)

**Biçim:** Model bu makinedeki **Sculta** ile kurulur. Kaynak, tek bir Sculta-Pipe metin dosyası
`hardware/kutu/kutu.pipe` (birim mm); çıktı olarak `kutu-govde.stl`, `kutu-kapak.stl`, `kutu-tapa.stl`
ve önizleme PNG'leri aynı klasöre yazılır. Bütün ölçüler dosyanın başında değişken; kumpasla ölçülen
değerler oraya yazılıp model yeniden üretilir.

**Yerleşim:**
- PDB tabanda, 30,5×30,5 mm aralıklı dört direğe (M3, delik çapı parametre) oturur.
- Pico, PDB'nin üstünde, kendi dört M2 deliğinden (47×11,4 mm) daha uzun dört direğe vidalanır. Pico
  51 mm, PDB 36 mm olduğu için Pico direkleri PDB'nin dışında kalır; PDB'ye çarpmaz.
- Yükseklik parametreleri: PDB altı boşluk, PDB üstü lehim/kablo payı, Pico altındaki parça payı,
  Pico üstündeki parça payı (74AHCT125 vb.). Kutu yüksekliği bunlardan hesaplanır.

**USB yuvası:**
- Pico'nun micro-USB'si kısa uçta; Pico, USB ucu bir kısa duvara bakacak şekilde konur ve uzunlamasına
  konumu bu duvara göre sabitlenir: soketin ağzı duvarın iç yüzüne ~0,5 mm kalır.
- Duvardaki pencere soketin değil, **kablo fişinin kalıp gövdesinin** ölçüsünde (varsayılan 12×8 mm +
  pay); fiş tam oturur. Pencerenin yüksekliği direk + kart kalınlığı + soket yüksekliğinden hesaplanır,
  yani parça payı değişince pencere de birlikte kayar.
- Kapakta, Pico'nun BOOTSEL düğmesinin tam üstünde, kürdan/tel ile basılabilecek küçük bir delik
  (kurtarma için; istenirse kapatılabilir parametre). Durum LED'i için de isteğe bağlı küçük bir ışık
  deliği.

**Soket yuvaları (12):**
- 10 × 1×3: FL, FR, RL, RR (LED), STR, ESC, G1, G2 (servo), SBUS (O4), FAN.
- 2 × 1×4: GPS, SD (sonraki adımlar için yedek).
- Uzun iki duvarda 5'er adet 1×3; USB'nin karşısındaki kısa duvarda 2 adet 1×4.
- Her yuva: duvardan geçen dikdörtgen pencere + içeride soket gövdesini saran ~3 mm derin bir çerçeve.
  Soket içeriden itilir, ağzı duvar dış yüzüyle aynı hizada durur; sıkı geçme (boşluk parametresi),
  istenirse bir damla yapıştırıcı. Soket gövde ölçüleri parametre (varsayılan 2,54×N + 0,1 genişlik,
  2,5 mm kalınlık; kumpasla doğrulanacak).
- Her yuvanın üstünde duvara kazınmış kısa etiket.
- Kullanılmayan yuvaları kapatmak için basılabilir kör tapa.

**Güç kabloları:** USB duvarında, USB penceresinin iki yanında birer oval geçiş deliği (batarya girişi
ve ESC gücü + O4 gücü); ölçüler parametre (kablo kalınlığına göre).

**Kapak:**
- 1,2 mm levha + içeride duvarlara oturan 1,2 mm kenar dudağı (kapağı hizalar, kutuyu sertleştirir).
- Soketli kısa duvar tarafında iki dil, gövdedeki yarıklara geçer; USB tarafında tek M2 vida, gövdenin
  köşesindeki bir çıkıntıya girer. Varsayılan: plastiğe doğrudan vida (pilot delik 1,7 mm);
  parametreyle M2 ısıl gömme somun (delik 3,2 mm).

**Araca bağlama:** Tabanın iki ucunda M3 delikli kulak (parametreyle kapatılabilir).

**Baskı:** Gövde tabanı aşağıda, kapak düz, desteksiz basılabilir; etiketler kazıma (çıkıntı değil).

## İnşa edene kalanlar

Kod düzeni, modül adları, varsayılan payların ince ayarı, OpenSCAD'de önizleme renkleri.
