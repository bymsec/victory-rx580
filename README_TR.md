# RX 580 sürümü — Türkçe kullanım notları

Bu depo, kendi yasal oyun dosyalarını kullanan Windows deneme başlatıcısıdır. Oyun dosyaları bu projeye dahil değildir.

## Önemli: bu bilgisayarda hemen çalıştırma

Bu sürümün mevcut teknik notlarında oyun sırasında yaklaşık **20–23 GB RAM kullanımı** ölçülmüş. Bu nedenle **16 GB RAM'li bilgisayarda güvenli ve kararlı çalışacağı söylenemez**. Bellek koruması Windows'un donmasını azaltmaya çalışır; sorunsuz çalışmayı garanti etmez. Ekran kartı sürücüsünün sıfırlanması veya bilgisayarın kilitlenmesi riski de raporlanmıştır. Deneme öncesi açık çalışmalarını kaydet.

RX 580 8 GB için yapılan önceki ölçümler tek bilgisayardan ve tek oturumlardan geliyor; FPS garantisi değildir. Bu depodaki IndexedMesh seçeneğinin FPS kazancı henüz doğrulanmış değil.

## Gerekenler

- Windows 10/11, 64 bit
- RX 580 8 GB (diğer kartlar doğrulanmadı)
- Oyunun sana ait dosyaları; oyun klasöründe `game_scarlett_master.exe` bulunmalı
- Rust kararlı araç zinciri ve MSVC C++ derleme araçları
- Mod menüsü için .NET 8

## Başlatıcıyı kullanma

Başlatıcıyı yönetici olarak çalıştırma. Oyun klasörünü doğrudan `game_scarlett_master.exe` dosyasını içeren klasör olarak seç.

PowerShell örneği:

```powershell
.\rx580\run_rx580.ps1 -GameDir "D:\Oyun\oyun-klasoru"
```

Deneysel IndexedMesh karşılaştırması:

```powershell
.\rx580\run_rx580.ps1 -GameDir "D:\Oyun\oyun-klasoru" -IndexedMesh
```

IndexedMesh seçeneği varsayılan olarak kapalıdır. Aynı sahne ve çözünürlükte normal ve deneysel çalıştırmayı karşılaştırmadan FPS artışı olduğu kabul edilmemeli.

## Oyun içi menüyü Türkçe yapma

Mod menüsü Türkçe dil seçeneğini destekliyor. Menü açıldıktan sonra **Tools (Araçlar)** sayfasına girip **Language / Dil** seçeneğinden **Türkçe**'yi seç. Seçim kaydedilir.

- Menü aç/kapat: 0 veya F8
- Yukarı/aşağı: ok tuşları
- Değeri değiştir: sağ/sol ok
- Seç: Enter
- Sayfa değiştir: Tab veya Page Up / Page Down

## Bilinen sorunlar

- Düşük FPS ve bölge yüklenirken takılma
- Eksik veya bulanık dokular
- AMD sürücüsünün sıfırlanması / GPU kilitlenmesi
- 16 GB RAM'de bellek yetersizliği ve sistem kararsızlığı

## Geliştirme durumu

Windows derleme kontrolünün geçmesi oyunun çalıştığını veya FPS'nin arttığını kanıtlamaz. Tam test ve gerçek RX 580 üzerinde aynı sahne A/B ölçümü yapılmadan bu sürüm kararlı olarak sunulmayacak.
