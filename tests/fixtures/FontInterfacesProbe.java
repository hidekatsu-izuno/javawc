import java.awt.Font;
import java.awt.font.MultipleMaster;
import java.awt.font.OpenType;
import java.lang.reflect.Field;

public final class FontInterfacesProbe implements OpenType, MultipleMaster {
    private final Font base = new Font("Dialog", Font.PLAIN, 12);

    public int getVersion() { return 0x10000; }
    public byte[] getFontTable(int tag) { return new byte[]{(byte) (tag >>> 24)}; }
    public byte[] getFontTable(String tag) { return new byte[]{(byte) tag.charAt(0)}; }
    public byte[] getFontTable(int tag, int start, int length) { return new byte[length]; }
    public byte[] getFontTable(String tag, int start, int length) { return new byte[length]; }
    public int getFontTableSize(int tag) { return tag == TAG_CMAP ? 32 : 0; }
    public int getFontTableSize(String tag) { return tag.equals("head") ? 16 : 0; }

    public int getNumDesignAxes() { return 1; }
    public float[] getDesignAxisRanges() { return new float[]{0, 1}; }
    public float[] getDesignAxisDefaults() { return new float[]{0.5f}; }
    public String[] getDesignAxisNames() { return new String[]{"weight"}; }
    public Font deriveMMFont(float[] axes) { return base; }
    public Font deriveMMFont(float[] widths, float stem, float cap, float x, float angle) {
        return base.deriveFont(cap);
    }

    public static void main(String[] args) throws Exception {
        int hash = 0;
        Field[] tags = OpenType.class.getFields();
        for (Field tag : tags) {
            hash += tag.getName().hashCode() ^ tag.getInt(null);
        }
        System.out.println(tags.length);
        System.out.println(hash);
        FontInterfacesProbe sample = new FontInterfacesProbe();
        OpenType tables = sample;
        System.out.println(tables.getVersion());
        System.out.println(tables.getFontTable(TAG_GLYF)[0]);
        System.out.println(tables.getFontTable("kern")[0]);
        System.out.println(tables.getFontTable(TAG_CMAP, 0, 4).length);
        System.out.println(tables.getFontTable("head", 2, 6).length);
        System.out.println(tables.getFontTableSize(TAG_CMAP));
        System.out.println(tables.getFontTableSize("head"));
        MultipleMaster axes = sample;
        System.out.println(axes.getNumDesignAxes());
        System.out.println(axes.getDesignAxisNames()[0]);
        System.out.println(axes.getDesignAxisRanges()[1]);
        System.out.println(axes.deriveMMFont(axes.getDesignAxisDefaults()).getSize());
        System.out.println(axes.deriveMMFont(new float[1], 1, 18, 9, 0).getSize());
    }
}
