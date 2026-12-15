package sample;

import java.util.ResourceBundle;
import java.util.spi.ResourceBundleControlProvider;

public class Extension implements ResourceBundleControlProvider {
    public ResourceBundle.Control getControl(String name) {
        if (!"ExtensionProbe$Words".equals(name)) return null;
        System.out.println("selected extension");
        return ResourceBundle.Control.getControl(ResourceBundle.Control.FORMAT_PROPERTIES);
    }
}
