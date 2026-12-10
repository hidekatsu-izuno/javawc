import java.lang.reflect.Modifier;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.function.Consumer;
import java.util.zip.CRC32;

public final class NativeLibraryProbe {
    private static void load(String label, String argument, Consumer<String> method) {
        try {
            method.accept(argument);
            System.out.println(label + "|loaded");
        } catch (NullPointerException | IllegalArgumentException | UnsatisfiedLinkError failure) {
            System.out.println(label + "|" + failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    private static void map(String label, String argument) {
        try {
            String mapped = System.mapLibraryName(argument);
            if (mapped.length() < 64) {
                System.out.println(label + "|" + mapped);
            } else {
                System.out.println(label + "|" + mapped.length());
            }
        } catch (NullPointerException | IllegalArgumentException failure) {
            System.out.println(label + "|" + failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    private static String repeat(char value, int count) {
        char[] chars = new char[count];
        Arrays.fill(chars, value);
        return new String(chars);
    }

    public static void main(String[] args) throws Exception {
        Runtime runtime = Runtime.getRuntime();
        System.out.println(Modifier.isNative(System.class
                .getDeclaredMethod("mapLibraryName", String.class).getModifiers()));

        String missing = "javawc_native_library_missing";
        for (String name : new String[] { null, "", missing, "../" + missing, "name\\with\\backslash" }) {
            load("System.loadLibrary", name, System::loadLibrary);
            load("Runtime.loadLibrary", name, runtime::loadLibrary);
            map("mapped", name);
        }
        for (String path : new String[] { null, "", missing, "/" + missing,
                "/" + missing + "//nested/", "/" + missing + "\0tail" }) {
            load("System.load", path, System::load);
            load("Runtime.load", path, runtime::load);
        }
        map("UTF16 at limit", repeat('\u4E00', 240));
        map("UTF16 past limit", repeat('\u4E00', 241));
        map("ASCII at limit", repeat('m', 240));
        load("oversized name", repeat('n', 241), System::loadLibrary);
        System.out.println("preserved code unit|" + (int) System.mapLibraryName("A\uD800B")
                .charAt(System.mapLibraryName("A").indexOf('A') + 1));

        System.setProperty("java.library.path", "/javawc-mutated");
        load("startup path", missing, System::loadLibrary);

        CRC32 crc = new CRC32();
        crc.update(new byte[] { 3, 6, 9 });
        System.out.println("runtime bindings|" + crc.getValue() + "|" + SecureRandom.getSeed(8).length);
    }
}
