# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.81× | ✅ |
| timer | 184,135 | 274,520 | 0.6708× | 0.68× | ✅ |
| app | 128,589 | 139,526 | 0.9216× | 0.92× | ✅ |
| http2 | 19,079 | 21,457 | 0.8892× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,617 | 0.9799× | 0.97× | ✅ |
| http-client | 34,433 | 37,476 | 0.9188× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,793 | 0.9396× | 0.94× | ✅ |
| http2-concurrent | 358,892 | 427,531 | 0.8395× | 0.85× | ✅ |
| websocket-64k | 84,753 | 159,959 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.65× | ✅ |
| upload | 416,846 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9281× | 0.93× | ✅ |
| pgsql | 23,109 | 26,631 | 0.8678× | 0.87× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.91× | ✅ |
| curl | 83,847 | 87,647 | 0.9567× | 0.96× | ✅ |
| dns | 229,409 | 233,624 | 0.9820× | 0.99× | ✅ |
| file | 103,586 | 129,515 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
