package main;

import api.Control;
import internal.Item;
import internal.Operation;

public class ModuleLinkageProbe {
    public static String bootstrap(java.lang.invoke.MethodHandles.Lookup lookup, String name,
                                   Class<?> type, java.lang.invoke.MethodType signature, Class<?> target) {
        System.out.println(name);
        return signature.toMethodDescriptorString() + ":" + target.getName();
    }

    static void mixed() {
        try { System.out.println(EarlyHandle.dynamic()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        try { System.out.println(EarlyHandle.made()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        try { System.out.println(EarlyHandle.mixed().toMethodDescriptorString()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
    }

    public static int answer() { return 42; }

    interface Sum { int apply(int a, int b); }
    interface Create { Object create(); }
    static class EarlyLambda {
        static void run() {
            try {
                Sum sum = Item::sum;
                System.out.println(sum.apply(4, 12));
            } catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class LaterLambda {
        static void run() {
            Sum sum = Item::sum;
            Create create = Item::new;
            System.out.println(Control.initialized);
            System.out.println(sum.apply(8, 7));
            System.out.println(create.create().getClass().getName());
        }
    }
    static void methodType() {
        try { System.out.println(EarlyHandle.signature().toMethodDescriptorString()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
    }
    static class Early {
        static void run() {
            try { System.out.println(Item.class.getName()); }
            catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class EarlyCall {
        static void run() {
            try { System.out.println(Item.sum(10, 11)); }
            catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class EarlyField {
        static void run() {
            try { System.out.println(Item.shared); }
            catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class EarlyNew {
        static void run() {
            try { System.out.println(new Item().get()); }
            catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class EarlyArray {
        static void run() {
            try { System.out.println(new Item[3].length); }
            catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class EarlyTest {
        static void run(Object arg) {
            try { System.out.println(arg instanceof Item); }
            catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        }
    }
    static class Cast {
        static void run(Object x) {
            System.out.println(x instanceof Item);
            System.out.println((Item)x == x);
        }
    }
    static class Later {
        static void run() {
            System.out.println(Item.class.getName());
            System.out.println(new Item[3].length);
            System.out.println(new Item[2][3][1].length);
            System.out.println(Control.initialized);
            System.out.println(Item.sum(3, 4));
            System.out.println(Control.initialized);
            Item value = new Item();
            value.value += Item.shared;
            Item.shared = value.get();
            Operation op = value;
            System.out.println(op.get() + Item.shared);
        }
    }

    static void deniedHandle() {
        try { System.out.println(EarlyHandle.sum()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
    }

    public static void main(String[] args) throws Throwable {
        EarlyLambda.run();
        methodType();
        deniedHandle();
        Early.run();
        EarlyCall.run();
        EarlyNew.run();
        EarlyField.run();
        EarlyArray.run();
        EarlyTest.run(new Object());
        Cast.run(null);
        System.out.println(Control.initialized);
        Module app = ModuleLinkageProbe.class.getModule();
        try { System.out.println(SignatureOnly.signature().toMethodDescriptorString()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        Control.exportTo(app);
        System.out.println(SignatureOnly.type().getName());
        EarlyLambda.run();
        methodType();
        deniedHandle();
        try { System.out.println(EarlyHandle.type().getName()); }
        catch (IllegalAccessError error) { System.out.println(error.getMessage()); }
        System.out.println(LaterHandle.sum() == LaterHandle.sum());
        System.out.println(LaterHandle.field() == LaterHandle.field());
        Early.run();
        EarlyCall.run();
        EarlyNew.run();
        EarlyField.run();
        EarlyArray.run();
        EarlyTest.run(new Object());
        System.out.println(LaterHandle.signature().toMethodDescriptorString());
        LaterLambda.run();
        Later.run();
        System.out.println((int) LaterHandle.sum().invokeExact(3, 8));
        System.out.println((int) LaterHandle.field().invokeExact());
        Cast.run(Control.instance());
        api.Reader.call();
        api.BeforeRead.call();
        Control.read(app);
        api.BeforeExport.call();
        app.addExports("privatepkg", Control.class.getModule());
        api.BeforeRead.call();
        api.BeforeExport.call();
        api.AfterExport.call();
        api.Reader.call();
        System.out.println(Control.back());
        mixed();
        Control.openTo(app);
        mixed();
        System.out.println(LaterHandle.dynamic());
        System.out.println(LaterHandle.dynamic());
        System.out.println(LaterHandle.mixed().toMethodDescriptorString());
        System.out.println(LaterHandle.made() == LaterHandle.made());
        System.out.println(LaterHandle.made().getClass().getName());
        System.out.println(hidden.Secret.number);
    }
}
