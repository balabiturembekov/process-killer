#[macro_export]
macro_rules! msg_processes_not_found {
    () => {
        "Подходящие процессы не найдены в системе."
    };
}
#[macro_export]
macro_rules! fmt_terminate_success {
    () => {
        "Успешно: Сигнал SIGTERM отправлен процессу '{}' (PID: {})"
    };
}
#[macro_export]
macro_rules! fmt_access_denied { () => { "Ошибка: Не удалось закрыть '{}' (PID: {}). Нет прав доступа." } }
#[macro_export]
macro_rules! fmt_not_found { () => { "Ошибка: Процесс с PID {} больше не существует в системе" } }

#[macro_export]
macro_rules! fmt_pid_reused_skipped {
    () => {
        "Предупреждение: Обнаружена подмена PID {}! Операция отменена ради безопасности."
    };
}
