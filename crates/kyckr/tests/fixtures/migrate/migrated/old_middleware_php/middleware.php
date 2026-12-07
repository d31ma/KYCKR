<?php
final class Middleware
{
    public static function before(): void
    {
        header('x-phase: seen-' . $_SERVER['REQUEST_METHOD']);
    }

    public static function after(): void
    {
        header('x-phase: seen-' . $_SERVER['REQUEST_METHOD']);
    }
}
