import java.awt.font.NumericShaper;
import java.awt.font.NumericShaper.Range;
import java.awt.font.TextAttribute;
import java.util.EnumSet;
import java.util.Collections;

public class NumericShaperProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void show(char[] text) {
        int hash = 1;
        for (char ch : text) hash = 31 * hash + ch;
        System.out.println(hash);
    }

    static void context(NumericShaper shaper) {
        char[] text = "က123 က45 શ67 ଅ89 A1".toCharArray();
        shaper.shape(text, 0, text.length);
        System.out.println(new String(text));
    }

    public static void main(String[] args) {
        for (Range r : Range.values()) {
            check(Range.valueOf(r.name()) == r);
            NumericShaper shaper = NumericShaper.getShaper(r);
            check(!shaper.isContextual());
            check(shaper.getRangeSet().contains(r));
            char[] digits = "001234567899".toCharArray();
            shaper.shape(digits, 1, 10);
            show(digits);
        }
        NumericShaper legacy = NumericShaper.getContextualShaper(
                NumericShaper.ARABIC | NumericShaper.DEVANAGARI, NumericShaper.ARABIC);
        char[] chars = "123 A123 ب 123 क456".toCharArray();
        legacy.shape(chars, 0, chars.length);
        show(chars);
        System.out.println(legacy.getRanges());
        System.out.println(legacy.hashCode());
        System.out.println(legacy.toString());
        EnumSet<Range> ranges = EnumSet.of(Range.THAI, Range.ARABIC, Range.EASTERN_ARABIC);
        NumericShaper shaper = NumericShaper.getContextualShaper(ranges);
        ranges.clear();
        check(shaper.isContextual() && !shaper.getRangeSet().contains(Range.ARABIC));
        check(shaper.getRangeSet().contains(Range.THAI));
        check(shaper.equals(NumericShaper.getContextualShaper(shaper.getRangeSet(), Range.EUROPEAN)));
        System.out.println(shaper.getRanges());
        chars = "1 ب23 ก45 abc6".toCharArray();
        shaper.shape(chars, 0, chars.length, Range.THAI);
        show(chars);
        chars = "123".toCharArray();
        legacy.shape(chars, 0, 3, NumericShaper.DEVANAGARI);
        show(chars);
        check(TextAttribute.NUMERIC_SHAPING != null);
        context(NumericShaper.getContextualShaper(EnumSet.of(Range.MYANMAR, Range.MYANMAR_SHAN)));
        context(NumericShaper.getContextualShaper(EnumSet.of(Range.GUJARATI, Range.ORIYA)));
        context(NumericShaper.getContextualShaper(NumericShaper.GUJARATI | NumericShaper.ORIYA));
        context(NumericShaper.getContextualShaper(EnumSet.allOf(Range.class)));
        context(NumericShaper.getContextualShaper(EnumSet.noneOf(Range.class)));
        try {
            NumericShaper.getContextualShaper(Collections.<Range>emptySet());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            NumericShaper.getShaper(3);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            legacy.shape(chars, -1, 1);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {}
    }
}
