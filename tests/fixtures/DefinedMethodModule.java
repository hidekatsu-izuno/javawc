interface DefinedMethodWide {
    Number convert();

    String duplicate();

    String preferred();

    static String interfaceStatic() {
        return "interface";
    }
}

interface DefinedMethodNarrow extends DefinedMethodWide {
    @Override
    Integer convert();
}

interface DefinedMethodPeer {
    String duplicate();

    String preferred();
}

abstract class DefinedMethodBase {
    public Object source() {
        return "base";
    }

    public static String classStatic() {
        return "class";
    }

    public final String preferred() {
        return "base";
    }
}

public abstract class DefinedMethodModule extends DefinedMethodBase
        implements DefinedMethodNarrow, DefinedMethodPeer {
    @Override
    public String source() {
        return "module";
    }

    public void take(DefinedMethodModule value) {}

    public void take(DefinedMethodModule[][] value) {}

    private void hidden() {}
}
