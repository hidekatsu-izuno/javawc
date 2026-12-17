import jakarta.el.*;
import java.util.Arrays;

public class ElArrayCoercionProbe {
    static class Context extends ELContext {
        public ELResolver getELResolver() { return new CompositeELResolver(); }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        Context c = new Context();
        c.setPropertyResolved(true);
        String[] words = {"42", "-3", null, ""};
        System.out.println(Arrays.toString(c.convertToType(words, int[].class)));
        System.out.println(Arrays.toString(c.convertToType(new int[]{4, -9}, String[].class)));
        System.out.println(Arrays.toString(c.convertToType(new short[]{1, 2}, Long[].class)));
        System.out.println(c.convertToType(words, Object[].class) == words);
        System.out.println(c.convertToType(new String[0], double[].class).length);
        int[][] nested = c.convertToType(new String[][]{{"7"}, {"3", "4"}}, int[][].class);
        System.out.println(Arrays.toString(nested[0]) + Arrays.toString(nested[1]));
        try { c.convertToType(new String[]{"bad"}, int[].class); }
        catch (ELException expected) { System.out.println("bad:" + c.isPropertyResolved()); }
    }
}
