/* Stays C (docs/zend.md, What stays C): version (REGISTER_PDO_CLASS_CONST_LONG_DEPRECATED_85,
 * php_pdo_register_driver_specific_ce), globals (CG(class_table), EG(persistent_list)) and budget (a dbh's driver_data, as the reference its
 * driver's declaration types it). */
#include "shim_pdo.h"

bool swr_zend_pdo_loaded(void) {
    return php_pdo_get_dbh_ce() != NULL;
}

bool swr_zend_pdo_declared(const char *name) {
    zend_class_entry *ce = php_pdo_get_dbh_ce();
    return ce && zend_hash_str_find(&ce->constants_table, name, strlen(name)) != NULL;
}

bool swr_zend_pdo_declare_long(const char *name, zend_long value) {
    /* Zend raises a fatal error for either, which would bail out of the caller. */
    if (!php_pdo_get_dbh_ce() || swr_zend_pdo_declared(name) || strcasecmp(name, "class") == 0) {
        return false;
    }
#if PHP_VERSION_ID >= 80500
    REGISTER_PDO_CLASS_CONST_LONG_DEPRECATED_85(name, value);
#else
    zend_declare_class_constant_long(php_pdo_get_dbh_ce(), name, strlen(name), value);
#endif
    return true;
}

void swr_zend_pdo_register_class(const pdo_driver_t *driver, const char *name) {
#if PHP_VERSION_ID >= 80400
    zend_class_entry *ce = zend_hash_str_find_ptr(CG(class_table), name, strlen(name));
    if (ce) {
        php_pdo_register_driver_specific_ce(driver, ce);
    }
#else
    (void) driver;
    (void) name;
#endif
}

void *swr_zend_pdo_driver_data(void *dbh) {
    return ((pdo_dbh_t *) dbh)->driver_data;
}

void swr_zend_pdo_forget_persistent(void *handle) {
    pdo_dbh_t *dbh = handle;
    if (!dbh->is_persistent || !dbh->persistent_id) {
        return;
    }
    zend_resource *resource =
        zend_hash_str_find_ptr(&EG(persistent_list), dbh->persistent_id, dbh->persistent_id_len);
    if (resource && resource->ptr == dbh) {
        resource->ptr = NULL;
        ZEND_ASSERT(dbh->refcount > 1);
        dbh->refcount--;
        zend_hash_str_del(&EG(persistent_list), dbh->persistent_id, dbh->persistent_id_len);
    }
}
