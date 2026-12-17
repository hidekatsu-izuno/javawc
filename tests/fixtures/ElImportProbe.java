import jakarta.el.*;

public class ElImportProbe {
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    public static void main(String[] args) {
        Context ctx = new Context();
        ImportHandler imports = ctx.getImportHandler();
        System.out.println(imports == ctx.getImportHandler());
        System.out.println(imports != new Context().getImportHandler());
        System.out.println(imports.resolveClass("String"));
        imports.importClass("java.util.ArrayList");
        System.out.println(imports.resolveClass("ArrayList"));
        imports.importPackage("java.util");
        System.out.println(imports.resolveClass("HashMap"));
        System.out.println(new Context().getImportHandler().resolveClass("HashMap"));
        imports.importClass("elimports.Deferred");
        imports.importStatic("elimports.Deferred.value");
        System.out.println(imports.resolveClass("Deferred") == elimports.Deferred.class);
        System.out.println(imports.resolveStatic("value") == elimports.Deferred.class);
        System.out.println("before field access");
        System.out.println(elimports.Deferred.value);
        System.out.println(imports.resolveClass("NoSuchClass"));
        imports.importStatic("java.lang.Math.PI");
        imports.importStatic("java.lang.Math.max");
        System.out.println(imports.resolveStatic("PI"));
        System.out.println(imports.resolveStatic("max"));
        System.out.println(imports.resolveStatic("min"));
        try {
            imports.importClass("String");
        } catch (ELException e) {
            System.out.println("invalid class");
        }
        try {
            imports.importStatic("max");
        } catch (ELException e) {
            System.out.println("invalid static");
        }
    }
}
