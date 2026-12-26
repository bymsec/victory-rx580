# RX 580 sürümü — Türkçe kullanım notları

Bu depo, kendi yasal oyun dosyalarını kullanan Windows deneme başlatıcısıdır. Oyun dosyaları bu projeye dahil değildir.

## Önemli: bu bilgisayarda hemen çalıştırma

Bu sürümün mevcut teknik notlarında oyun sırasında yaklaşık **20–23 GB RAM kullanımı** ölçülmüş. Bu nedenle **16 GB RAM'li bilgisayarda güvenli ve kararlı çalışacağı söylenemez**. Bellek koruması oyun özel belleği 13 GB'ı aşarsa veya boş fiziksel bellek 2,5 GB'ın altına inerse oyunu kapatır. Bu, donma riskini azaltmak içindir; sorunsuz çalışmayı garanti etmez ve oyun erken kapanabilir. Ekran kartı sürücüsünün sıfırlanması veya bilgisayarın kilitlenmesi riski de raporlanmıştır. Deneme öncesi açık çalışmalarını kaydet.

RX 580 8 GB için yapılan önceki ölçümler tek bilgisayardan ve tek oturumlardan geliyor; FPS garantisi değildir. IndexedMesh seçeneğinin FPS kazancı henüz doğrulanmış değil.

## Gerekenler

- Windows 10/11, 64 bit
- RX 580 8 GB (diğer kartlar doğrulanmadı)
- Oyunun sana ait dosyaları; oyun klasöründe `game_scarlett_master.exe` bulunmalı
- Resmi Microsoft DirectX Agility SDK'dan edinilen `D3D12Core.dll`
- Mod menüsü pakete dahil; ayrıca .NET SDK kurman gerekmez

## Windows paketi

GitHub Actions derlemesi tamamlandığında `victory-rx580-windows-x64-Turkce` adlı ZIP paketi oluşur. Pakette Windows başlatıcısı, Türkçe mod menüsü, gerekli atlama listeleri ve bu kılavuz bulunur. Oyun dosyaları ve `D3D12Core.dll` pakete eklenmez. `D3D12Core.dll` dosyasını resmi Microsoft DirectX Agility SDK kaynağından edinip paketteki `target\release\D3D12` klasörüne koymalısın.

## Başlatıcıyı kullanma

1. ZIP dosyasını tamamen normal bir klasöre çıkar.
2. `D3D12Core.dll` dosyasını `target\release\D3D12` klasörüne koy.
3. **`Baslat-RX580.bat`** dosyasına çift tıkla.
4. Oyun klasörünün tam yolunu yaz. Bu klasörde `game_scarlett_master.exe` bulunmalı.
5. Başlatıcı gerekli dosyaları kontrol eder ve oyunu çalıştırır.

Başlatıcıyı yönetici olarak çalıştırma. Oyun dosyaları bu pakete dahil değildir.

Elle PowerShell kullanmak istersen:
```powershell
.\rx580\run_rx580.ps1 -GameDir "D:\Oyun\oyun-klasoru"
```

Deneysel IndexedMesh karşılaştırması için komutun sonuna `-IndexedMesh` eklenir. Aynı sahne ve çözünürlükte karşılaştırmadan FPS artışı olduğu kabul edilmemeli.

## Oyun içi menü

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

Windows derlemesinin geçmesi oyunun çalıştığını veya FPS'nin arttığını kanıtlamaz. Gerçek RX 580 üzerinde aynı sahnede A/B testi yapılmadan sürüm kararlı sayılmaz.
