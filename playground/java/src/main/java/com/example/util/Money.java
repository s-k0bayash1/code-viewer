package com.example.util;

public record Money(int yen) {
    public static Money of(int yen) {
        return new Money(yen);
    }
}
