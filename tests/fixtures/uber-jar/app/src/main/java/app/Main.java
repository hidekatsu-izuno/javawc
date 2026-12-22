package app;

import java.io.InputStream;
import java.util.ServiceLoader;
import spi.Value;

public class Main {
    public static void main(String[] args) throws Exception {
        System.out.println(library.External.class.getName());
        int sum = 0;
        for (Value value : ServiceLoader.load(Value.class)) {
            System.out.println(value.getClass().getName());
            sum += value.get();
        }
        System.out.println(sum);
        try (InputStream in = Main.class.getResourceAsStream("/sample.txt")) {
            System.out.println(in.read());
        }
    }
}
