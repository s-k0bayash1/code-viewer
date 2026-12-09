package com.example.shop;

import com.example.util.Money;

public class App {
    private final Cart cart = new Cart();

    public static void main(String[] args) {
        App app = new App();
        for (String arg : args) {
            app.cart.add(arg, Money.of(100));
        }
        app.cart.items().forEach(item -> System.out.println(item));
    }
}
