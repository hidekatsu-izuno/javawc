import java.lang.reflect.Method;
import java.util.Arrays;

public final class StringCopyAndResizeProbe {
    private static void copy(String value, int begin, int end, char[] destination, int offset) {
        try {
            value.getChars(begin, end, destination, offset);
            System.out.println(Arrays.toString(destination));
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getSimpleName() + " " + expected.getMessage());
        }
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        for (String value : new String[] {"abcd", "ābćd", "a\ud800\ud83d\ude03"}) {
            System.out.println(value.length());
            copy(value, 0, value.length(), new char[6], 1);
            copy(value, -1, 3, new char[4], 0);
            copy(value, 1, 5, new char[4], 0);
            copy(value, 2, 1, new char[4], 0);
            copy(value, 8, 6, null, -5);
            copy(value, 1, -1, null, -5);
            copy(value, 2, 3, new char[2], 2);
            copy(value, 2, 3, new char[2], -1);
            copy(value, 0, 2, new char[2], Integer.MAX_VALUE);
            copy(value, 2, 3, null, 0);
            copy(value, 2, 3, null, -1);
            copy(value, 0, 0, new char[2], 2);
            copy(value, 0, 0, new char[2], 3);
        }

        StringBuilder builder = new StringBuilder("persist");
        builder.setLength(3);
        builder.setLength(7);
        System.out.println(builder.length() + " " + (int) builder.charAt(3) + " "
                + (int) builder.charAt(6) + " " + builder.capacity());
        builder.setLength(40);
        System.out.println(builder.length() + " " + (int) builder.charAt(39) + " " + builder.capacity());
        try {
            builder.setLength(-2);
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getSimpleName() + " " + expected.getMessage());
        }

        StringBuffer buffer = new StringBuffer("café");
        buffer.setLength(2);
        buffer.setLength(4);
        System.out.println(buffer.length() + " " + (int) buffer.charAt(2) + " " + buffer.capacity());

        try {
            Method blank = String.class.getMethod("isBlank");
            for (String text : new String[] {"", " \t\n\u001c\u1680\u2000\u2028\u3000", "\u00a0", "\u2007",
                    "\u202f", "\u180e", " \ud83d\ude03 ", "\ud800", "a"}) {
                System.out.println(blank.invoke(text));
            }
        } catch (NoSuchMethodException unavailable) {
            System.out.println("isBlank unavailable");
        }
    }
}
