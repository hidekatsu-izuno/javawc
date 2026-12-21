import jakarta.el.ELException;
import jakarta.el.ImportHandler;

public class ElImportConflictProbe {
    public static class Outer {
        public static class Inner {
            static { System.out.println("initialized"); }
        }
    }

    public static void main(String[] args) {
        ImportHandler direct = new ImportHandler();
        direct.importClass("java.util.Date");
        direct.importClass("java.util.Date");
        try {
            direct.importClass("java.sql.Date");
            throw new AssertionError("class conflict missed");
        } catch (ELException expected) {
            System.out.println(direct.resolveClass("Date") == java.util.Date.class);
        }
        direct.importClass("ElImportConflictProbe.Outer.Inner");
        System.out.println(direct.resolveClass("Inner") == Outer.Inner.class);
        System.out.println(direct.resolveClass(null) == null);
        System.out.println(direct.resolveClass("java.util.Date") == null);
        try {
            direct.resolveStatic(null);
            throw new AssertionError("null static name accepted");
        } catch (NullPointerException expected) {
            System.out.println("null static");
        }
        direct.importStatic("java.lang.Integer.MAX_VALUE");
        try {
            direct.importStatic("java.lang.Long.MAX_VALUE");
            throw new AssertionError("member conflict missed");
        } catch (ELException expected) {
            System.out.println(direct.resolveStatic("MAX_VALUE") == Integer.class);
        }

        ImportHandler packages = new ImportHandler();
        packages.importPackage("java.util");
        packages.importPackage("java.util");
        System.out.println(packages.resolveClass("ArrayList") == java.util.ArrayList.class);
        System.out.println(packages.resolveClass("List") == null);
        packages.importPackage("java.sql");
        try {
            packages.resolveClass("Date");
            throw new AssertionError("package conflict missed");
        } catch (ELException expected) {
            packages.importClass("java.sql.Date");
            System.out.println(packages.resolveClass("Date") == java.sql.Date.class);
        }
        ImportHandler cached = new ImportHandler();
        System.out.println(cached.resolveClass("HashMap") == null);
        cached.importPackage("java.util");
        System.out.println(cached.resolveClass("HashMap") == null);
        System.out.println(cached.resolveClass("Date") == java.util.Date.class);
        cached.importClass("java.sql.Date");
        System.out.println(cached.resolveClass("Date") == java.util.Date.class);
        cached.importClass("missing.ArrayList");
        System.out.println(cached.resolveClass("ArrayList") == java.util.ArrayList.class);
    }
}
