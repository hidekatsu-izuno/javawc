import java.util.Objects;

public class NullFallbackProbe {
    static int effects;

    static int[] fallback() {
        effects++;
        return new int[5];
    }

    static void check(int[] value, int[] other) {
        System.out.println(Objects.requireNonNullElseGet(value, NullFallbackProbe::fallback).length);
        System.out.println(effects);
        try {
            System.out.println(Objects.requireNonNullElse(value, other).length);
            System.out.println(value.length);
            System.out.println(other.length);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        int[] data = new int[3];
        check(null, data);
        check(data, null);
        check(null, null);
        check(data, data);
    }
}
