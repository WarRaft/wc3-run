// The map's own FDF that names models (tests/maps/fdf-models.sh).
type framehandle extends handle
type originframetype extends handle
native ConvertOriginFrameType takes integer i returns originframetype
native BlzGetOriginFrame takes originframetype frameType, integer index returns framehandle
native BlzLoadTOCFile takes string TOCFile returns boolean
native BlzCreateFrame takes string name, framehandle owner, integer priority, integer createContext returns framehandle

library FdfModelsTests initializer Init

    private function Init takes nothing returns nothing
        call FogEnable(false)
        call FogMaskEnable(false)
        call BlzLoadTOCFile("UI\\Models.toc")
        call BlzCreateFrame("ModelsScreen", BlzGetOriginFrame(ConvertOriginFrameType(0), 0), 0, 0)
    endfunction

endlibrary
