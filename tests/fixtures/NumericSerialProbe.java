import java.awt.font.NumericShaper;
import java.awt.font.NumericShaper.Range;
import java.io.*;
import java.util.EnumSet;

public class NumericSerialProbe {
    private static NumericShaper[] samples() {
        Range[] ranges = Range.values();
        NumericShaper[] result = new NumericShaper[ranges.length + 5];
        result[0] = NumericShaper.getShaper(NumericShaper.ETHIOPIC);
        result[1] = NumericShaper.getContextualShaper(
                NumericShaper.ARABIC | NumericShaper.THAI, NumericShaper.THAI);
        result[2] = NumericShaper.getContextualShaper(EnumSet.of(Range.ARABIC, Range.THAI));
        result[3] = NumericShaper.getContextualShaper(
                EnumSet.of(Range.THAI, Range.NKO, Range.DEVANAGARI), Range.THAI);
        result[4] = NumericShaper.getContextualShaper(EnumSet.of(Range.NKO), Range.NKO);
        for (int i = 0; i < ranges.length; i++) result[i + 5] = NumericShaper.getShaper(ranges[i]);
        return result;
    }

    private static void show(NumericShaper shaper) {
        char[] digits = "0123456789 ب23 ก45 क67".toCharArray();
        shaper.shape(digits, 0, digits.length);
        System.out.println(shaper.getRanges() + " " + shaper.getRangeSet() + " " + new String(digits));
    }

    public static void main(String[] args) throws Exception {
        NumericShaper[] original = samples();
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                for (NumericShaper shaper : original) {
                    show(shaper);
                    out.writeObject(shaper);
                    out.writeObject(shaper);
                    show(shaper);
                }
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                for (NumericShaper source : original) {
                    NumericShaper shaper = (NumericShaper) in.readObject();
                    if (shaper != in.readObject()) throw new AssertionError("shared shaper");
                    System.out.println(shaper + " " + shaper.equals(source) + " " + source.equals(shaper));
                    show(shaper);
                }
            }
        }
    }
}
