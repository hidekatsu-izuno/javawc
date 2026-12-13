package nativeprobe;

import java.lang.invoke.MethodHandles;

public class NativeAccessTransfer {
    static class Reader {
        static boolean enabled(Module module) {
            return module.isNativeAccessEnabled();
        }
    }

    public static void main(String[] args) throws Exception {
        try (var input = NativeAccessTransfer.class.getResourceAsStream("/reader.bin")) {
            MethodHandles.lookup().defineClass(input.readAllBytes());
        }
        System.out.println(Reader.enabled(NativeAccessTransfer.class.getModule()));
        System.out.println(Reader.enabled(Object.class.getModule()));
        System.out.println(Reader.enabled(java.sql.Driver.class.getModule()));
        System.out.println(Reader.enabled(javax.xml.parsers.DocumentBuilder.class.getModule()));
    }
}
