<?php
// Reject a PHP-owned easy handle even on direct calls outside a coroutine.
// The application object belongs to that easy handle for its entire lifetime.
$easy = curl_init();
$context = new stdClass();
$weak = WeakReference::create($context);
curl_setopt($easy, CURLOPT_PRIVATE, $context);
unset($context);

$multi = swoole_native_curl_multi_init();
set_error_handler(static function (int $level, string $message): bool {
    if (!str_ends_with($message, 'The given handle is not initialized in coroutine')) {
        return false;
    }
    echo "native handle rejected\n";
    return true;
}, E_WARNING);
foreach (['add', 'remove'] as $operation) {
    $call = "swoole_native_curl_multi_{$operation}_handle";
    var_dump($call($multi, $easy) === CURLM_BAD_EASY_HANDLE);
    var_dump(swoole_native_curl_multi_errno($multi) === CURLM_BAD_EASY_HANDLE);
}
restore_error_handler();
unset($multi);
var_dump($weak->get() !== null && curl_getinfo($easy, CURLINFO_PRIVATE) === $weak->get());
unset($easy);
var_dump($weak->get());

// Editing the public marker must not abandon a live multi's easy handle.
Swoole\Coroutine\run(static function () {
    $multi = curl_multi_init();
    $multi->in_coroutine = false;
    $easy = curl_init();
    var_dump(curl_multi_add_handle($multi, $easy) === CURLM_OK);
    unset($multi->in_coroutine);
    var_dump(curl_multi_remove_handle($multi, $easy) === CURLM_OK);
});
