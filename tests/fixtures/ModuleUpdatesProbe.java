package main;

import api.Control;
import java.util.ServiceLoader;
import java.util.ServiceConfigurationError;

public class ModuleUpdatesProbe {
    static final Module APP = ModuleUpdatesProbe.class.getModule();
    static final Module LIB = Control.class.getModule();
    static final Module BASE = String.class.getModule();
    static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("accepted");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
        }
    }
    static void status() throws Exception {
        try (var module = LIB.getResourceAsStream("internal/payload.txt");
             var relative = Control.type().getResourceAsStream("payload.txt")) {
            System.out.println("resource " + (module == null ? -1 : module.read()) + " "
                + (relative == null ? -1 : relative.read()));
        }
        try {
            System.out.println("providers " + ServiceLoader.load(Control.type()).iterator().hasNext());
        } catch (ServiceConfigurationError error) {
            System.out.println("service inaccessible");
        }
        var value = Control.type().getDeclaredField("value");
        System.out.println("private " + (value.trySetAccessible() ? value.getInt(null) : -1));
        System.out.println("lib " + LIB.canRead(APP) + " " + LIB.isExported("internal", APP)
            + " " + LIB.isOpen("internal", APP) + " " + LIB.isOpen("internal", BASE)
            + " " + LIB.isExported("internal") + " " + LIB.isOpen("internal"));
    }
    public static void main(String[] args) throws Exception {
        System.out.println(APP.canUse(api.Message.class));
        APP.addUses(api.Message.class);
        System.out.println(ServiceLoader.load(api.Message.class).iterator().next().text());
        APP.addUses(Control.type());
        status();
        attempt(() -> LIB.addReads(APP));
        attempt(() -> LIB.addExports("internal", APP));
        attempt(() -> LIB.addOpens("internal", APP));
        attempt(() -> LIB.addUses(Runnable.class));
        attempt(() -> Control.missing(APP));
        attempt(() -> APP.addExports(null, null));
        attempt(() -> APP.addOpens("main", null));
        attempt(() -> APP.addUses(null));
        attempt(() -> APP.addReads(null));
        System.out.println(Control.read(APP) == LIB);
        status();
        System.out.println(Control.exportTo(APP) == LIB);
        status();
        System.out.println(Control.openTo(APP) == LIB);
        status();
        System.out.println(LIB.addOpens("internal", BASE) == LIB);
        status();
        System.out.println(APP.canUse(Runnable.class));
        try {
            ServiceLoader.load(Runnable.class);
            System.out.println("unexpected service");
        } catch (ServiceConfigurationError expected) {
            System.out.println("undeclared");
        }
        System.out.println(APP.addUses(Runnable.class) == APP);
        System.out.println(APP.canUse(Runnable.class) + " " + LIB.canUse(Runnable.class));
        System.out.println(ServiceLoader.load(Runnable.class).iterator().hasNext());
        System.out.println(APP.getDescriptor().uses().contains("java.lang.Runnable"));
        System.out.println(Module.class.getMethod("addUses", Class.class).invoke(APP, AutoCloseable.class) == APP);
        System.out.println(APP.canUse(AutoCloseable.class));
        System.out.println(Module.class.getMethod("addUses", Class.class).getGenericParameterTypes()[0].getTypeName());
        Module first = new ClassLoader() {}.getUnnamedModule();
        Module second = new ClassLoader() {}.getUnnamedModule();
        System.out.println(first.addExports("missing", APP) == first);
        System.out.println(LIB.canRead(first) + " " + LIB.canRead(second));
        Control.read(first);
        Control.openTo(first);
        System.out.println(LIB.canRead(first) + " " + LIB.canRead(second));
        System.out.println(LIB.isOpen("internal", first) + " " + LIB.isOpen("internal", second));
    }
}
