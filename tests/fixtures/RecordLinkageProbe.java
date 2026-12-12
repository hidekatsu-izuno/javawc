import java.lang.constant.MethodTypeDesc;

public class RecordLinkageProbe {
    record Metadata(MethodTypeDesc descriptor) {}
    record Ready(String name) {}

    public static void main(String[] args) throws Exception {
        Class<?> metadata = Class.forName("RecordLinkageProbe$Metadata");
        System.out.println(metadata.getName() + "/" + metadata.isRecord());
        var components = Ready.class.getRecordComponents();
        System.out.println(components[0].getName() + "/" + components[0].getType().getName());
    }
}
