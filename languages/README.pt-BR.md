# Scorpion's Rebar: Resizable BAR para placas NVIDIA, AMD e Intel Arc

[English](../README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · **Português (Brasil)** · [Русский](README.ru.md) · [Türkçe](README.tr.md) · [Français](README.fr.md) · [日本語](README.ja.md) · [Magyar](README.hu.md)

> Esta é uma versão curta. A [página em inglês](../README.md) tem tudo e é sempre a mais atual. A partir da versão 1.8.0, o instalador e o programa Games seguem o idioma do Windows; na lista no canto superior direito você pode escolher outro. A tela do próprio pendrive está em inglês.

**Você fala português? Ajude a gente!** Nenhum falante nativo revisou esta página ainda, então não podemos garantir que tudo esteja certo. Se quiser, [ajude a corrigir](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml): basta mandar a frase errada e como você diria. Não precisa saber programar.

Um pendrive dá Resizable BAR a placas **NVIDIA** e **AMD** quando a BIOS não consegue, **sem flashear nada**: sem BIOS modificada e sem mudanças na placa de vídeo. Um pequeno programa no pendrive abre a janela grande e depois inicia o Windows ou o Linux.

- **Para todos os jogos e programas**, até você reiniciar. Toda vez que ligar o PC, inicie pelo pendrive.
- **Fácil de desfazer.** Reinicie sem o pendrive e a janela grande some. Só ficam os ajustes do driver de vídeo que você mudou, até você desfazê-los.
- **Com o Secure Boot (inicialização segura) desativado ou ativado.**
- **Grátis.**

**[Baixar a versão mais recente](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> Nada é flasheado, então nenhum flash malsucedido pode inutilizar sua placa-mãe. Eu uso no meu próprio PC, e até agora ninguém relatou danos. Se uma inicialização der errado, segure o botão de ligar, tire o pendrive e ligue o PC como sempre. Se a tela continuar preta, sem nem mesmo a imagem da BIOS, tire o cabo de energia da tomada por 30 segundos. Salve seu trabalho antes e, se você usa o BitLocker, tenha sua chave de recuperação em mãos. Leia [Antes de começar](#antes-de-começar).

## Funciona na minha placa?

| Situação | Placa |
|---|---|
| ✅ Funciona (testado por nós ou por usuários) | GTX 1650, GTX 1660 Super, GTX 1660 Ti, RTX 2060 6 GB, RTX 2060 12 GB, RTX 2060 Super, RTX 2070, RTX 2070 Super, RTX 2080 Super, RTX 2080 Ti, RTX 3060 12 GB, RTX 5060 Ti 16 GB, GTX 1050 Ti, GTX 1060 6 GB, GTX 1070, GTX 1080, GTX 1080 Ti, Titan Xp, AMD RX 6750 GRE 12 GB, AMD RX 7600, AMD RX 6600, AMD RX 6600M, AMD RX 5500 XT, AMD RX 580, AMD RX 560 4 GB, AMD RX 470, AMD RX Vega 56 |
| 🟡 Ainda não testado: conte para a gente como foi | As outras RTX 20 e GTX 16; em placas-mãe cuja BIOS não tem a opção Resizable BAR, as RTX 30, 40 e 50 e as AMD RX 400 a RX 9000, RX Vega e Radeon VII; as outras GTX 10 e a Titan V, só a partir da versão 1.9.3 |
| ❌ Não é possível | GTX 900 e anteriores; AMD R9, R7 e anteriores; vídeo integrado ao processador; placas-mãe sem UEFI |

Sua placa ainda não foi testada? Na primeira vez, aperte **R**: ele só cria um relatório e não muda nada. Por favor, [mande para a gente](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose).

Você tem uma RTX 30 ou mais nova, ou uma AMD, e sua BIOS tem a opção Resizable BAR? Use essa opção: você não precisa do pendrive.

## Antes de começar

- Na configuração da BIOS, **ative Above 4G Decoding**. Esse ajuste não existe? Em um PC de mesa, ele nem sempre é mais necessário: com Windows, a versão 1.9.3 pode funcionar sem ele.
- O PC precisa conseguir iniciar por UEFI. Se o Windows foi instalado do jeito antigo (no `msinfo32`, o modo da BIOS não é *UEFI*), também funciona na maioria das placas-mãe: o instalador adiciona os arquivos de inicialização que faltam.
- **BitLocker ou criptografia do dispositivo:** tenha sua **chave de recuperação** em mãos, porque o Windows pode pedi-la.
- ⚠️ **Se você escolher um pendrive no instalador, tudo o que está nele será apagado.**

## Como usar

1. Baixe `Scorpions-Rebar-<version>-Setup.exe` em [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest) e abra-o (Windows 10 e 11). O instalador não tem um certificado pago, então o Windows pode mostrar *O Windows protegeu o computador*: clique em *Mais informações* e depois em *Executar assim mesmo*.
2. Escolha seu pendrive e clique em **Criar**. O instalador escolhe a versão certa conforme o Secure Boot esteja ativado ou não, e diz o que fazer depois. Com uma RX 400, RX 500, RX Vega ou Radeon VII, ele também pergunta se deve ativar o ajuste de que o driver da AMD precisa: clique em *Sim*.
3. Reinicie, abra o menu de boot (F12 na Gigabyte, F8 na ASUS, F11 na MSI e na ASRock) e escolha a linha `UEFI:` do pendrive.
4. Aperte uma tecla:

   | Tecla | O que faz |
   |---|---|
   | **Enter** (ou espere 10 segundos) | Inicia o sistema com a janela grande |
   | **N** | Inicia o sistema como sempre |
   | **R** | Só cria um relatório; não muda nada |

5. A tela pode ficar preta por um ou dois minutos. Se nada aparecer depois de 5 minutos, segure o botão de ligar, tire o pendrive e ligue o PC como sempre.
6. No Windows, abra `Scorpions-Rebar-Games.exe` no pendrive. Com uma placa NVIDIA, clique em **Ativar para todos os meus jogos**: sem isso, o driver da NVIDIA não usa a janela grande na maioria dos jogos. Com uma placa AMD, ele mostra se o driver da AMD usa a janela.

**Está ativado?** No *GPU-Z*, abra *Advanced* e escolha *Resizable BAR*: veja o tamanho da janela. Sem o programa são 256 MB. O que vale é o tamanho: nas GTX 16 e RTX 20, o aplicativo da NVIDIA sempre diz que não, e isso é normal.

## Com o Secure Boot ativado

Só na primeira vez você precisa aprovar a chave deste projeto. As telas azuis estão em inglês:

1. *Security Violation*: aperte Enter.
2. *Press any key to perform MOK management*: aperte uma tecla em até 10 segundos.
3. Escolha **Enroll key from disk**, depois o pendrive e depois `scorpions-rebar.cer`.
4. Escolha **View key 0** para conferir a chave. Embaixo de *[Fingerprint]* tem que estar:

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   Se for diferente, pare: escolha **Continue** e depois **No**. Se for igual: aperte Enter, escolha **Continue** e depois **Yes**.
5. Escolha **Reboot** e inicie de novo pelo pendrive.

## O que esperar

Não espere milagres: alguns jogos ficam mais rápidos, outros ficam iguais e outros ficam mais lentos. **Achar o melhor**, no programa Games, mede um jogo com ajustes diferentes e diz qual é o melhor.

O programa do pendrive não lê nem altera os arquivos ou a memória de nenhum jogo, e não instala drivers.

## Se não funcionar

Reinicie sem o pendrive. Depois [mande um relatório](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose) com o arquivo `scorpions-rebar.txt` do pendrive. Você pode escrever em português. Conte para a gente também se funcionou!

Mais detalhes na página em inglês: [placas AMD](../README.md#amd-cards), [Secure Boot](../README.md#with-secure-boot-on), [problemas e soluções](../README.md#if-it-does-not-work).

## Licença

É código aberto sob a [GNU GPL, versão 3](../LICENSE.md): você pode usar de graça, compartilhar, modificar e publicar sua própria versão, sempre com a mesma licença e com o código-fonte. O [crédito](../CREDIT.md) deve ser mantido em cada cópia e em cada versão modificada, e uma versão modificada deve dizer que foi modificada. O que vale são os textos em inglês. O crédito é esta linha:

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

Os únicos downloads oficiais estão na página de [Releases](https://github.com/Wallsy19/scorpions-rebar/releases) deste projeto. Este projeto não foi feito, apoiado nem aprovado pela NVIDIA ou pela AMD.
