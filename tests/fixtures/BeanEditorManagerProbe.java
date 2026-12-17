import java.beans.PropertyEditor;
import java.beans.PropertyEditorManager;
import java.beans.PropertyEditorSupport;

public class BeanEditorManagerProbe {
    public static class Sample {}
    public static class SampleEditor extends PropertyEditorSupport {}
    public static class Custom extends PropertyEditorSupport {}
    public static void main(String[] args) {
        PropertyEditorManager manager = new PropertyEditorManager();
        String[] path = PropertyEditorManager.getEditorSearchPath();
        System.out.println("default=" + path[0]);
        PropertyEditorManager.setEditorSearchPath(path);
        path[0] = "changed";
        PropertyEditorManager.getEditorSearchPath()[0] = "other";
        System.out.println("copy=" + PropertyEditorManager.getEditorSearchPath()[0]);
        PropertyEditor a = PropertyEditorManager.findEditor(Sample.class);
        System.out.println("convention=" + (a instanceof SampleEditor));
        PropertyEditorManager.registerEditor(Sample.class, Custom.class);
        PropertyEditor b = PropertyEditorManager.findEditor(Sample.class);
        System.out.println("custom=" + (b instanceof Custom));
        System.out.println("fresh=" + (b != PropertyEditorManager.findEditor(Sample.class)));
        PropertyEditorManager.registerEditor(Sample.class, null);
        System.out.println("cleared=" + (PropertyEditorManager.findEditor(Sample.class) instanceof SampleEditor));
        System.out.println("unknown=" + (PropertyEditorManager.findEditor(Object.class) == null));
        for (Class<?> type : new Class<?>[]{byte.class, short.class, int.class, Long.class, Float.class, Double.class, String.class}) {
            PropertyEditor editor = PropertyEditorManager.findEditor(type);
            editor.setAsText("12");
            System.out.println(type.getName() + "=" + editor.getValue() + "/" + editor.getJavaInitializationString());
            editor.setAsText(null);
            System.out.println(editor.getValue() == null);
        }
        PropertyEditor text = PropertyEditorManager.findEditor(String.class);
        text.setAsText("\b\t\n\f\r\"\\~\0日本\ud83d\ude00\ud800");
        System.out.println(text.getJavaInitializationString());
        PropertyEditor editor = PropertyEditorManager.findEditor(boolean.class);
        editor.setValue("false");
        System.out.println("nonBoolean=" + editor.getValue() + "/" + editor.getAsText()
                + "/" + editor.getJavaInitializationString());
        editor.setValue(1);
        System.out.println("number=" + editor.getAsText());
        editor.setAsText("TrUE");
        System.out.println(editor.getTags()[1] + "/" + editor.getAsText());
        try {
            editor.setAsText("bad");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("bad boolean");
        }
        PropertyEditorManager.setEditorSearchPath(new String[] {"missing", "editors"});
        PropertyEditor pathEditor = PropertyEditorManager.findEditor(Object.class);
        System.out.println("path=" + pathEditor.getClass().getName());
        PropertyEditorManager.setEditorSearchPath(null);
        System.out.println("empty=" + PropertyEditorManager.getEditorSearchPath().length);
        System.out.println(PropertyEditorManager.findEditor(Integer.class) == null);
        System.out.println(PropertyEditorManager.findEditor(int.class) != null);
    }
}
