package eltest;

import jakarta.el.ELException;
import jakarta.el.ImportHandler;

public class ElImportModuleProbe {
    public static void main(String[] args) {
        ImportHandler handler = new ImportHandler();
        handler.importClass("published.Visible");
        System.out.println(handler.resolveClass("Visible").getName());
        handler.importStatic("published.Visible.read");
        System.out.println(handler.resolveStatic("read").getName());
        handler.importClass("concealed.Hidden");
        try {
            handler.resolveClass("Hidden");
            throw new AssertionError("concealed class accepted");
        } catch (ELException expected) {
            System.out.println("concealed");
        }
        try {
            handler.importStatic("concealed.Hidden.write");
            throw new AssertionError("concealed member accepted");
        } catch (ELException expected) {
            System.out.println(handler.resolveStatic("write") == null);
        }
        ImportHandler wildcard = new ImportHandler();
        wildcard.importPackage("concealed");
        System.out.println(wildcard.resolveClass("Hidden") == null);
    }
}
