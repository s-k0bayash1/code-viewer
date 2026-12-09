package com.example.util;

// Money.of と同じ名前のメソッドがある
public record Range(int from, int to) {
    public static Range of(int from, int to) {
        return new Range(from, to);
    }
}
