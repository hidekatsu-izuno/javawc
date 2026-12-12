import java.util.Arrays;

public class NullDetailProbe {
    static NullDetailProbe missing;
    static String[] names = { null };
    static byte[] bytes;
    static int calls;
    String value;

    static class Broken {
        static String text;
        static int size = text.length();
    }

    static class LongAscii { static int size = fail('x'); }
    static class LongUnicode { static int size = fail('あ'); }
    static class LongThread { static int size = fail((char) 0); }

    static int fail(char unit) {
        char[] text = new char[3000];
        Arrays.fill(text, unit == 0 ? 't' : unit);
        if (unit == 0) {
            Thread.currentThread().setName(new String(text));
            throw new RuntimeException();
        }
        throw new RuntimeException(new String(text));
    }

    static void savedDetail(int which) {
        for (int attempt = 0; attempt < 2; attempt++) {
            try {
                System.out.println(which == 0 ? LongAscii.size : which == 1 ? LongUnicode.size : LongThread.size);
            } catch (LinkageError failure) {
                Throwable cause = failure.getCause();
                String message = cause == null ? null : cause.getMessage();
                if (message != null) {
                    System.out.println(message.length() + " " + (int) message.charAt(message.length() - 1));
                }
            }
        }
    }

    interface Target {
        long run(long a, double b, String text, Object[] data, String[][] grid);
    }

    static long invoke(Target target) {
        return target.run(sideEffect(), 5.0, "a", null, null);
    }

    static long earlierFailure() { throw new ArithmeticException("first"); }

    static void arguments() {
        try {
            invoke(null);
        } catch (NullPointerException failure) {
            System.out.println(failure.getMessage());
        }
        System.out.println(invoke((a, b, text, data, grid) -> a + (long) b + text.length()));
        try {
            ((Target) null).run(earlierFailure(), 0, null, null, null);
        } catch (ArithmeticException failure) {
            System.out.println(failure);
        }
    }

    static String fetch() { return null; }
    static int sideEffect() { return ++calls; }

    static void test(long wide, NullDetailProbe arg, String[] array, int k) {
        NullDetailProbe local = null;
        try {
            switch (k) {
                case 0: System.out.println(missing.value); break;
                case 1: arg.value = "a"; break;
                case 2: local.toString(); break;
                case 3: fetch().substring(sideEffect(), sideEffect()); break;
                case 4: System.out.println(array[2]); break;
                case 5: array[2] = ""; break;
                case 6: System.out.println(array.length); break;
                case 7: throw null;
                case 8: arg.value.toString(); break;
                case 9: ((String) null).length(); break;
                case 10: missing.equals(null); break;
                case 11: names[0].length(); break;
                case 12: System.out.println(bytes[2]); break;
                case 13: synchronized (arg) { break; }
                case 14: throw new NullPointerException("explicit");
            }
        } catch (NullPointerException failure) {
            System.out.println(failure.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int i = 0; i < 15; i++) {
            test(1L, i == 8 ? new NullDetailProbe() : null, null, i);
        }
        System.out.println(calls);
        arguments();
        for (int i = 0; i < 2; i++) {
            try {
                System.out.println(Broken.size);
            } catch (LinkageError failure) {
                System.out.println(failure);
                System.out.println(failure.getCause());
            }
        }
        for (int i = 0; i < 3; i++) savedDetail(i);
    }
}
