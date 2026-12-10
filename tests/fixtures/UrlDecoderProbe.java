import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.URLDecoder;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class UrlDecoderProbe {
    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        System.out.println(URLDecoder.class.getModifiers());
        for (String input : new String[]{
                "same", "a+b%20c%2B", "日本😀", "unchanged\ud800", "a%00b", "%F0%9F%98%80", "%EF%BB%BFa",
                "%ED%A0%80", "%ED%A0x%80", "%C3+%A9", "%41%", "%", "%a", "%g0", "%0g", "%+g",
                "%+1", "%-0", "%-1", "%１２", "%Ｆｆ", "%٠١", ""}) {
            check(input, "UTF-8");
        }
        check("%C3%A9%s", "UTF-8");
        check("pre%E9+post", "ISO-8859-1");
        check("a%80%81x%96z", "windows-1252");
        check("%FF%FE%41%00x%FE%FF%00%42", "UTF-16");
        check("%82%A0|%82%A2", "Shift_JIS");
        check("unchanged", "Invalid/Charset");
        check("+", "Invalid/Charset");
        check("%", "Invalid/Charset");
        check("%41", "Invalid/Charset");
        check("", "");
        check("", null);
        check(null, "UTF-8");
        check(null, "Invalid/Charset");
        System.out.println("default/" + codeUnits(URLDecoder.decode("a+b%C3%A9")));
        Method charset;
        try {
            charset = URLDecoder.class.getMethod("decode", String.class, Charset.class);
        } catch (NoSuchMethodException expected) {
            System.out.println("charset overload absent");
            return;
        }
        check(charset, "%E9+%2B", StandardCharsets.ISO_8859_1);
        check(charset, "%+1", StandardCharsets.UTF_8);
        check(charset, "unchanged", null);
        check(charset, null, null);
    }

    private static void check(String input, String encoding) {
        try {
            result(input, URLDecoder.decode(input, encoding));
        } catch (Exception error) {
            error(error);
        }
    }

    private static void check(Method method, String input, Charset encoding) throws Exception {
        try {
            result(input, (String) method.invoke(null, input, encoding));
        } catch (InvocationTargetException error) {
            error(error.getCause());
        }
    }

    private static void result(String input, String result) {
        System.out.println(codeUnits(input) + "/" + codeUnits(result) + "/" + (input == result));
    }

    private static void error(Throwable error) {
        System.out.println(error.getClass().getSimpleName() + "/" + error.getMessage());
    }

    private static String codeUnits(String text) {
        StringBuilder units = new StringBuilder();
        for (int i = 0; i < text.length(); i++) {
            units.append(Integer.toHexString(text.charAt(i))).append(',');
        }
        return units.toString();
    }
}
