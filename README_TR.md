# RX 580 sürümü — Türkçe kullanım notları

Bu depo, kendi yasal oyun dosyalarını kullanan Windows deneme başlatıcısıdır. Oyun dosyaları bu projeye dahil değildir.

## Önemli: bu bilgisayarda hemen çalıştırma

Bu sürümün mevcut teknik notlarında oyun sırasında yaklaşık **20–23 GB RAM kullanımı** ölçülmüş. Bu nedenle **16 GB RAM'li bilgisayarda güvenli ve kararlı çalışacağı söylenemez**. Bu dalda başlatıcının bellek koruması varsayılan olarak oyun özel belleği 13 GB'ı aşarsa veya boş fiziksel bellek 2,5 GB'ın altına inerse oyunu kapatır. Bu, donma riskini azaltmak içindir; sorunsuz çalışmayı garanti etmez ve oyun erken kapanabilir. Ekran kartı sürücüsünün sıfırlanması veya bilgisayarın kilitlenmesi riski de raporlanmıştır. Deneme öncesi açık çalışmalarını kaydet.

RX 580 8 GB için yapılan önceki ölçümler tek bilgisayardan ve tek oturumlardan geliyor; FPS garantisi değildir. Bu depodaki IndexedMesh seçeneğinin FPS kazancı henüz doğrulanmış değil.

## Gerekenler

- Windows 10/11, 64 bit
- RX 580 8 GB (diğer kartlar doğrulanmadı)
- Oyunun sana ait dosyaları; oyun klasöründe `game_scarlett_master.exe` bulunmalı
- Rust kararlı araç zinciri ve MSVC C++ derleme araçları
- Mod menüsü için .NET 8

## Windows paketi

GitHub Actions derlemesi tamamlandığında `Windows Türkçe paket` işinin `OldWolf-RX580-Turkce` adlı çıktısında ZIP paketi bulunur. Pakette Windows başlatıcısı, Türkçe mod menüsü, gerekli atlama listeleri ve bu kılavuz bulunur. Oyun dosyaları ve `D3D12Core.dll` lisans ve dağıtım nedeniyle pakete eklenmez. `D3D12Core.dll` dosyasını resmi Microsoft DirectX Agility SDK kaynağından edinip paketteki `D3D12` klasörüne koymalısın.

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

Mod menüsü Türkçe dil seçeneğini destekliyor. Menü ilk açılışta artık **Türkçe** gelir. Daha önce dil seçimini kaydettiysen o tercih korunur. İstersen **Araçlar → Dil** bölümünden değiştirebilirsin.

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
