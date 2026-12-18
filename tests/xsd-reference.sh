# OpenJDK 11 duplicates missing-attribute callbacks. Use an unaffected JDK
# for just these probes. Always compile javawc for the requested release.
xsd_reference_java() {
    local probe=$1 release=$2 requested=$3 candidate version
    shift 3
    case "$release/$probe" in
        11/XmlValidationEventsProbe|11/DomEntityLocationProbe|11/DomSchemaLocationProbe|11/DomSchemaErrorsProbe|11/DomSchemaEndProbe)
            for candidate in "${JAVAWC_XSD_REFERENCE_JAVA:-}" "$@" java; do
                [[ -n $candidate ]] || continue
                version=$("$candidate" -XshowSettings:properties -version 2>&1 |
                    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
                if (( version >= 17 )); then
                    printf '%s\n' "$candidate"
                    return
                fi
            done
            echo "Set JAVAWC_XSD_REFERENCE_JAVA to a JDK 17+ java executable for $probe" >&2
            return 1
            ;;
    esac
    printf '%s\n' "$requested"
}
