import java.lang.invoke.MethodHandles;

public class ConcatRecipeProbe {
    final String name;
    ConcatRecipeProbe(String name) { this.name = name; }

    public static Object resolve(MethodHandles.Lookup lookup, String name, Class<?> type) {
        System.out.println("resolve " + name);
        if (name.equals("pattern")) return "x\2\1";
        return new ConcatRecipeProbe(name);
    }
    public String toString() {
        System.out.println("render " + name);
        if (name.equals("fail")) throw new IllegalStateException("render");
        return name;
    }
    static String run(int i) {
        switch (i) {
            case 0: return ConcatRecipes.test0();
            case 1: return ConcatRecipes.test1();
            case 2: return ConcatRecipes.test2();
            case 3: return ConcatRecipes.test3();
            case 4: return ConcatRecipes.test4();
            case 5: return ConcatRecipes.test5();
            case 6: return ConcatRecipes.test6();
            case 7: return ConcatRecipes.test7();
            case 8: return ConcatRecipes.test8();
            case 9: return ConcatRecipes.test9();
            case 10: return ConcatRecipes.test10();
            case 11: return ConcatRecipes.test11();
            default: return ConcatRecipes.test12();
        }
    }
    public static void main(String[] args) {
        for (int i = 0; i < 13; i++) {
            for (int j = 0; j < 2; j++) {
                try {
                    System.out.println(i + " " + run(i));
                } catch (BootstrapMethodError e) {
                    System.out.println(i + " " + e.getCause());
                }
            }
        }
    }
}
