import java.util.function.Function;

public final class WrapperDecodeProbe {
    private static void decode(Function<String, ? extends Number> parser, String... inputs) {
        for (String input : inputs) {
            try {
                System.out.println(input + "|" + parser.apply(input));
            } catch (RuntimeException error) {
                System.out.println(input + "|" + error.getClass().getSimpleName() + "|" + error.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        decode(Byte::decode, "127", "-128", "+0x7f", "-#80", "0177", "-0200", "+0X10", "00",
                "128", "-129", "0x80", "-0x81", "0x80000000", "0x+1", "#-1", "+", "", null,
                "0178", "+١٢");
        decode(Short::decode, "32767", "-32768", "+0x7fff", "-#8000", "077777", "-0100000",
                "32768", "-32769", "0x8000", "0x-1", "0", "");
        decode(Integer::decode, "-0x80000000", "+0x7fffffff", "0x80000000");
        decode(Long::decode, "-0x8000000000000000", "+0x7fffffffffffffff", "0x8000000000000000");
        System.out.println((Byte.decode("1") == Byte.valueOf((byte) 1)) + "|"
                + (Short.decode("1") == Short.valueOf((short) 1)));
        System.out.println(Byte.class.getMethod("decode", String.class).getReturnType().getName());
        System.out.println(Short.class.getMethod("decode", String.class).getReturnType().getName());
        System.out.println(Byte.class.getMethod("decode", String.class).getExceptionTypes()[0].getName());
        System.out.println(Short.class.getMethod("decode", String.class).getExceptionTypes()[0].getName());
    }
}
