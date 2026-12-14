import javax.imageio.plugins.tiff.*;
import java.util.Arrays;
import java.util.List;

public class TiffProbe {
    static class Mode extends TIFFTag {
        Mode() {
            super("Mode", 12, 1 << TIFF_SHORT);
            addValueName(10, "ten");
            addValueName(1, "one");
        }
    }

    public static void main(String[] args) {
        for (int i = TIFFTag.MIN_DATATYPE; i <= TIFFTag.MAX_DATATYPE; i++) {
            String name = TIFFField.getTypeName(i);
            System.out.println(name + " " + TIFFField.getTypeByName(name) + " " + TIFFTag.getSizeOfType(i));
        }
        var mode = new Mode();
        var custom = new TIFFTagSet(List.of(mode, new TIFFTag("Nested", 1, FaxTIFFTagSet.getInstance())));
        System.out.println(Arrays.toString(mode.getNamedValues()) + " " + mode.getValueName(10));
        System.out.println(custom.getTagNames().first() + " " + custom.getTagNumbers().first());
        System.out.println(custom.getTag("Nested").isIFDPointer() + " " + (custom.getTag(12) == mode));
        try {
            custom.getTagNumbers().remove(1);
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        var base = BaselineTIFFTagSet.getInstance();
        System.out.println(base == BaselineTIFFTagSet.getInstance());
        for (var set : new TIFFTagSet[] {base, ExifGPSTagSet.getInstance(), ExifInteroperabilityTagSet.getInstance(),
                ExifParentTIFFTagSet.getInstance(), ExifTIFFTagSet.getInstance(), FaxTIFFTagSet.getInstance(),
                GeoTIFFTagSet.getInstance()}) {
            System.out.println(set.getTagNumbers().size() + " " + set.getTagNames().size());
            for (int n : set.getTagNumbers()) {
                var t = set.getTag(n);
                System.out.println(t.getName() + " " + n + " " + t.getDataTypes() + " " + t.getCount());
                if (t.hasValueNames()) {
                    for (int value : t.getNamedValues()) System.out.println(value + " " + t.getValueName(value));
                }
                if (t.getTagSet() != null) System.out.println(t.getTagSet().getTagNames().size());
            }
        }
        var width = base.getTag(BaselineTIFFTagSet.TAG_IMAGE_WIDTH);
        var small = new TIFFField(width, 65535L);
        var large = new TIFFField(width, 65536L);
        System.out.println(small.getType() + " " + (int)small.getAsChars()[0] + " " + large.getAsLongs()[0]);
        System.out.println(Arrays.toString(small.getAsInts()));
        var any = new TIFFTag("Any", 60000, 0x3ffe);
        Object[] data = {new byte[] {-1}, new String[] {"1.5"}, new char[] {65535},
                new long[] {4294967295L}, new long[][] {{123L, 3L}}, new byte[] {-128},
                new byte[] {-2}, new short[] {-5}, new int[] {-25}, new int[][] {{-3, 2}},
                new float[] {12.5f}, new double[] {-5.75}, new long[] {72}};
        for (int i = 0; i < data.length; i++) {
            var field = new TIFFField(any, i + 1, 1, data[i]);
            System.out.println(field.getValueAsString(0) + " " + field.isIntegral() + " " + field.getAsInt(0)
                    + " " + field.getAsLong(0) + " " + field.getAsFloat(0) + " " + field.getAsDouble(0));
        }
        var rational = new TIFFField(base.getTag("XResolution"), TIFFTag.TIFF_RATIONAL, 2);
        rational.getAsRational(1)[0] = 72;
        System.out.println(rational.getTagNumber() + " " + rational.isIntegral() + " "
                + rational.getAsRationals()[1][0] + " " + rational.getAsRational(0)[0]);
        try {
            new TIFFField(width, TIFFTag.TIFF_FLOAT, 1);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid field");
        }
    }
}
