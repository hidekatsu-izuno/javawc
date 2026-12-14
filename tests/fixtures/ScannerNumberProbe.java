import java.io.StringReader;
import java.util.InputMismatchException;
import java.util.Locale;
import java.util.NoSuchElementException;
import java.util.Scanner;

public class ScannerNumberProbe {
    static void integers() {
        Scanner s = new Scanner(new StringReader("-128 127 128 32768 -2147483648 2147483648 9223372036854775808 nope"));
        System.out.println(s.hasNextByte() + "/" + s.nextByte() + "/" + s.nextByte());
        System.out.println(s.hasNextByte() + "/" + s.hasNextShort() + "/" + s.nextShort());
        try {
            s.nextShort();
        } catch (InputMismatchException expected) {
            System.out.println(s.nextInt());
        }
        System.out.println(s.hasNextInt() + "/" + s.nextInt() + "/" + s.match().group());
        System.out.println(s.hasNextInt() + "/" + s.hasNextLong() + "/" + s.nextLong());
        try {
            s.nextLong();
        } catch (InputMismatchException expected) {
            System.out.println(s.hasNextBigInteger() + "/" + s.nextBigInteger());
        }
        try {
            s.nextInt();
        } catch (InputMismatchException expected) {
            System.out.println("bad/" + s.next());
        }
        try {
            s.nextLong();
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    static void bases() {
        Scanner s = new Scanner("7f -80 ff 10000 101 7fffffff -8000000000000000 Z ZZ 100");
        System.out.println((s.useRadix(16) == s) + "/" + s.radix() + "/" + s.hasNextByte(16) + "/" + s.nextByte(16));
        System.out.println(s.nextByte() + "/" + s.hasNextShort(16) + "/" + s.nextShort(16));
        System.out.println(s.hasNextShort() + "/" + s.nextInt());
        System.out.println(s.hasNextInt(2) + "/" + s.nextInt(2) + "/" + s.radix() + "/" + s.nextInt());
        System.out.println(s.hasNextLong(16) + "/" + s.nextLong(16));
        System.out.println(s.hasNextBigInteger(36) + "/" + s.nextBigInteger(36) + "/" + s.nextInt(36));
        System.out.println(s.reset().radix() + "/" + s.nextInt());
        for (int n : new int[]{0, 1, -1, 37}) {
            Scanner invalid = new Scanner("11");
            try { invalid.useRadix(n); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
            try { System.out.println(invalid.hasNextInt(n)); }
            catch (RuntimeException e) { System.out.println(e.getClass().getName()); }
        }
    }

    static void decimals() {
        Scanner s = new Scanner("1,234 -1,234.25 .5 6.02e3 0x1.8p2 +Infinity NaN -0.000123400 1,23 1f １２３").useLocale(Locale.US);
        System.out.println(s.nextInt() + "/" + s.hasNextDouble() + "/" + s.nextDouble());
        System.out.println(s.hasNextFloat() + "/" + s.nextFloat() + "/" + s.nextDouble());
        System.out.println(s.hasNextBigDecimal() + "/" + s.nextDouble() + "/" + s.nextFloat() + "/" + s.nextDouble());
        System.out.println(s.hasNextBigDecimal() + "/" + s.nextBigDecimal().toPlainString());
        System.out.println(s.hasNextInt() + "/" + s.next() + "/" + s.hasNextDouble() + "/" + s.next() + "/" + s.nextInt());

        Scanner de = new Scanner("12.345 1.234,56 3,75").useLocale(Locale.GERMANY);
        System.out.println(de.locale().equals(Locale.GERMANY) + "/" + de.nextInt() + "/" + de.nextBigDecimal() + "/" + de.nextFloat());
        System.out.println(de.reset().locale().equals(Locale.getDefault(Locale.Category.FORMAT)));
    }

    public static void main(String[] args) {
        integers();
        bases();
        decimals();
    }
}
