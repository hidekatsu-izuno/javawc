import java.io.InputStream;
import java.io.StreamTokenizer;
import java.io.StringReader;
import java.lang.reflect.Field;

public final class LateBuiltinFieldProbe {
    public static void main(String[] args) throws Exception {
        java.lang.invoke.MethodHandles.Lookup lookup = java.lang.invoke.MethodHandles.lookup();
        for (String name : new String[] {"LateTokenizer", "LateChildTokenizer", "LateShadowTokenizer"}) {
            try (InputStream in = LateBuiltinFieldProbe.class.getResourceAsStream("/" + name + ".bin")) {
                lookup.defineClass(in.readAllBytes());
            }
        }
        run();
    }

    static void run() throws Exception {
        LateChildTokenizer token = new LateChildTokenizer();
        token.ttype = 71;
        token.nval = 3.25;
        String label = new String("label");
        token.sval = label;
        StreamTokenizer base = (StreamTokenizer) (Object) token;
        System.out.println(base.ttype + "/" + base.nval + "/" + (base.sval == label));
        Field field = StreamTokenizer.class.getField("ttype");
        System.out.println(field.getInt(token));
        field.setInt(token, 43);
        System.out.println(token.ttype + "/" + token.nval + "/" + (token.sval == label));
        LateShadowTokenizer child = new LateShadowTokenizer();
        child.ttype = 11;
        field.setInt(child, 17);
        System.out.println("shadow " + child.ttype + "/" + field.getInt(child));
        System.out.println("identity " + (token.getClass().getField("ttype").getDeclaringClass() == StreamTokenizer.class));
        try {
            LateChildTokenizer absent = null;
            absent.ttype = 7;
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}

class LateTokenizer extends StreamTokenizer {
    public LateTokenizer() {
        super(new StringReader(""));
    }
}

class LateChildTokenizer extends LateTokenizer {
    public LateChildTokenizer() {}
}

class LateShadowTokenizer extends LateChildTokenizer {
    public int ttype;
}
