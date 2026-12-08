# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `245cf64` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,008 | 15,745 | 0.8897× | 0.89× | ✅ |
| echo-1k | 17,064 | 18,706 | 0.9122× | 0.91× | ✅ |
| json | 22,256 | 23,582 | 0.9438× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 6,998 | 8,482 | 0.8250× | 0.82× | ✅ |
| timer | 206,045 | 327,427 | 0.6293× | 0.63× | ✅ |
| app | 130,419 | 141,207 | 0.9236× | 0.92× | ✅ |
| http2 | 19,944 | 21,355 | 0.9340× | 0.92× | ✅ |
| table | 222,581 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,086 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,841 | 52,291 | 0.9723× | 0.97× | ✅ |
| http-client | 35,600 | 37,711 | 0.9440× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,595 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,896 | 109,373 | 0.9774× | 0.98× | ✅ |
| wss | 102,129 | 105,253 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,050 | 17,835 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 360,983 | 422,098 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,416 | 0.6550× | 0.65× | ✅ |
| upload | 417,577 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,353 | 64,872 | 0.5141× | 0.52× | ✅ |
| client | 19,032 | 20,468 | 0.9299× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,291 | 25,377 | 0.9178× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,411 | 88,032 | 0.9589× | 0.96× | ✅ |
| dns | 231,766 | 234,660 | 0.9877× | 0.99× | ✅ |
| file | 110,144 | 140,042 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
