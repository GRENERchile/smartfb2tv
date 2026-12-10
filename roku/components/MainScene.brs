sub init()
    m.statusLbl = m.top.findNode("statusLbl")
    m.histList = m.top.findNode("histList")
    m.video = m.top.findNode("videoPlayer")
    m.historyItems = []

    m.histList.observeField("itemSelected", "onHistSelected")
    m.video.observeField("state", "onVideoState")
    loadHistory()
    m.histList.setFocus(true)
end sub

sub onArgsReceived(event as Object)
    args = event.getData()
    if args = invalid then return
    sUrl = ""
    if args.DoesExist("streamUrl") then sUrl = args.streamUrl
    if sUrl = "" and args.DoesExist("streamurl") then sUrl = args.streamurl
    if sUrl = "" then return

    vTitle = "Video de Facebook"
    if args.DoesExist("title") and args.title <> "" then vTitle = args.title

    subUrl = ""
    if args.DoesExist("subUrl") then subUrl = args.subUrl
    if subUrl = "" and args.DoesExist("suburl") then subUrl = args.suburl

    startSec = 0
    if args.DoesExist("pos")
        if type(args.pos) = "roString" or type(args.pos) = "String"
            startSec = Int(Val(args.pos))
        else
            startSec = Int(args.pos)
        end if
    end if

    saveToHistory(vTitle, sUrl, subUrl)
    playStream(vTitle, sUrl, subUrl, startSec)
end sub

sub playStream(vTitle as String, sUrl as String, subUrl as String, startSec as Integer)
    m.statusLbl.text = "Reproduciendo: " + vTitle
    content = CreateObject("roSGNode", "ContentNode")
    content.url = sUrl
    content.title = vTitle
    content.streamFormat = "mp4"
    if startSec > 2
        content.playStart = startSec
    end if
    if subUrl <> ""
        content.subtitleTracks = [{ Language: "spa", Description: "SFb2TV", TrackName: subUrl }]
        content.subtitleConfig = { TrackName: subUrl }
    end if

    m.video.content = content
    m.video.visible = true
    m.video.control = "play"
    m.video.setFocus(true)
end sub

sub onVideoState()
    st = m.video.state
    if st = "finished"
        stopVideo()
        m.statusLbl.text = "Video finalizado."
    else if st = "error"
        errMsg = m.video.errorMsg
        stopVideo()
        m.statusLbl.text = "Error reproduciendo (puede que el enlace haya caducado): " + errMsg
    end if
end sub

sub stopVideo()
    m.video.control = "stop"
    m.video.visible = false
    m.histList.setFocus(true)
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if press and key = "back" and m.video.visible
        stopVideo()
        return true
    end if
    return false
end function

sub loadHistory()
    sec = CreateObject("roRegistrySection", "sfb2tv_hist")
    raw = sec.Read("items")
    if raw <> ""
        parsed = ParseJson(raw)
        if type(parsed) = "roArray"
            m.historyItems = parsed
        end if
    end if
    renderHistory()
end sub

sub saveToHistory(vTitle as String, sUrl as String, subUrl as String)
    newArr = [{ title: vTitle, url: sUrl, subUrl: subUrl }]
    for each it in m.historyItems
        if it.url <> sUrl and newArr.Count() < 12
            newArr.Push(it)
        end if
    end for
    m.historyItems = newArr
    sec = CreateObject("roRegistrySection", "sfb2tv_hist")
    sec.Write("items", FormatJson(m.historyItems))
    sec.Flush()
    renderHistory()
end sub

sub renderHistory()
    root = CreateObject("roSGNode", "ContentNode")
    if m.historyItems.Count() = 0
        item = root.CreateChild("ContentNode")
        item.title = "(Vacío - Proyecta un video desde SFb2TV en tu PC)"
    else
        for each it in m.historyItems
            item = root.CreateChild("ContentNode")
            item.title = it.title
        end for
    end if
    m.histList.content = root
end sub

sub onHistSelected()
    idx = m.histList.itemSelected
    if idx >= 0 and idx < m.historyItems.Count()
        it = m.historyItems[idx]
        playStream(it.title, it.url, it.subUrl, 0)
    end if
end sub
