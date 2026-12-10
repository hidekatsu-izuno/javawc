public class IntegralDecodeProbe {
    public static void main(String[] args) throws Exception {
        for (String input : new String[] {
                "63", "+63", "-63", "077", "-077", "0", "00", "-0", "0x3f", "0X3f", "+#3f", "#3f",
                "0x7fffffff", "-0x80000000", "0x80000000", "-0x80000001", "0x7fffffffffffffff",
                "-0x8000000000000000", "0x8000000000000000", "-0x8000000000000001", "１２", "#ＦＦ",
                "", "+", "-", "0x", "-#", "#", "-08", "0x+1", "0x-1", "--1", "0b11", " 3", "3 ", null}) {
            try {
                System.out.println("int/" + input + "=" + Integer.decode(input));
            } catch (RuntimeException exception) {
                System.out.println("int/" + input + failure(exception));
            }
            try {
                System.out.println("long/" + input + "=" + Long.decode(input));
            } catch (RuntimeException exception) {
                System.out.println("long/" + input + failure(exception));
            }
        }
        System.out.println("cached=" + (Integer.decode("#7f") == Integer.valueOf(127))
                           + "/" + (Long.decode("-0x80") == Long.valueOf(-128L)));
        System.out.println(Long.class.getMethod("decode", String.class).invoke(null, "077"));
    }

    private static String failure(RuntimeException exception) {
        return " -> " + exception.getClass().getSimpleName() + ":" + exception.getMessage();
    }
}
