public class DefinedFieldModule extends DefinedFieldParent {
    public static int staticValue = initialize();
    public static final long READ_ONLY = 42;
    public int marker = 19;
    public byte small = -6;
    public char letter = '雪';
    public boolean flag;
    public float floating = -0.0f;
    public double wide;
    public DefinedFieldModule self;
    public String[] labels;
    private int secret = 5;

    private static int initialize() {
        if (DefinedFieldProbe.failInitialization) throw new IllegalStateException("initializer");
        DefinedFieldProbe.initialized++;
        return 31;
    }

    public String values() {
        return marker + ":" + small + ":" + letter + ":" + flag + ":" + floating
                + ":" + wide + ":" + (self == this) + ":" + labels[0] + ":" + secret;
    }
}
